//! Testes de integração da instalação vanilla (sem rede real).

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fogueira_core::http::{HttpClient, HttpRequest, HttpResponse, sha1_file, sha1_hex};
use fogueira_core::minecraft::game::platform;
use fogueira_core::minecraft::{FogoGame, ensure_natives_installed, ensure_version_installed};
use fogueira_core::paths::Paths;

const CLIENT_BYTES: &[u8] = b"fake-client-jar-1.20.1";
const LIB_BYTES: &[u8] = b"fake-library-bytes";
const ASSET_A: &[u8] = b"hello-assets-a";
const ASSET_B: &[u8] = b"hello-assets-b";

struct MockHttp {
    manifest_json: String,
    version_json: String,
    asset_index_json: String,
    asset_by_hash: BTreeMap<String, Vec<u8>>,
    downloads: AtomicUsize,
}

impl MockHttp {
    fn new() -> Self {
        let client_hash = sha1_hex(CLIENT_BYTES);
        let lib_hash = sha1_hex(LIB_BYTES);
        let version_json = format!(
            r#"{{"id":"1.20.1","name":"1.20.1","mainClass":"net.minecraft.client.main.Main","javaVersion":{{"majorVersion":17}},"downloads":{{"client":{{"url":"https://meta.test/client.jar","sha1":"{client_hash}","size":{}}}}},"assetIndex":{{"id":"1.20.1","url":"https://meta.test/assets.json"}},"arguments":{{"jvm":["-Xmx2G"],"game":["--username","${{auth_player_name}}"]}},"libraries":[{{"name":"com.example:lib:1.0","downloads":{{"artifact":{{"path":"com/example/lib/1.0/lib-1.0.jar","url":"https://meta.test/lib.jar","sha1":"{lib_hash}","size":{}}}}}}}]}}"#,
            CLIENT_BYTES.len(),
            LIB_BYTES.len()
        );
        let version_hash = sha1_hex(version_json.as_bytes());
        let manifest_json = format!(
            r#"{{"latest":{{"release":"1.20.1","snapshot":"24w01a"}},"versions":[{{"id":"1.20.1","type":"release","url":"https://meta.test/1.20.1.json","sha1":"{version_hash}","time":"2023-01-01T00:00:00+00:00","releaseTime":"2023-01-01T00:00:00+00:00"}}]}}"#
        );
        let hash_a = sha1_hex(ASSET_A);
        let hash_b = sha1_hex(ASSET_B);
        let asset_index_json = format!(
            r#"{{"objects":{{"a.txt":{{"hash":"{hash_a}","size":{}}},"b.txt":{{"hash":"{hash_b}","size":{}}}}}}}"#,
            ASSET_A.len(),
            ASSET_B.len()
        );
        let mut asset_by_hash = BTreeMap::new();
        asset_by_hash.insert(hash_a, ASSET_A.to_vec());
        asset_by_hash.insert(hash_b, ASSET_B.to_vec());
        Self {
            manifest_json,
            version_json,
            asset_index_json,
            asset_by_hash,
            downloads: AtomicUsize::new(0),
        }
    }
}

impl HttpClient for MockHttp {
    fn request(&self, req: HttpRequest) -> Result<HttpResponse, String> {
        let body = if req.url.contains("version_manifest_v2") {
            self.manifest_json.clone()
        } else if req.url.contains("1.20.1.json") {
            self.version_json.clone()
        } else {
            return Err(format!("URL inesperada: {}", req.url));
        };
        Ok(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body,
        })
    }

    fn download(&self, req: HttpRequest) -> Result<Vec<u8>, String> {
        self.downloads.fetch_add(1, Ordering::SeqCst);
        if req.url.contains("client.jar") {
            Ok(CLIENT_BYTES.to_vec())
        } else if req.url.contains("lib.jar") {
            Ok(LIB_BYTES.to_vec())
        } else if req.url.contains("assets.json") {
            Ok(self.asset_index_json.clone().into_bytes())
        } else if req.url.contains("resources.download.minecraft.net") {
            let hash = req.url.rsplit('/').next().unwrap_or_default();
            self.asset_by_hash
                .get(hash)
                .cloned()
                .ok_or_else(|| format!("asset desconhecido: {hash}"))
        } else {
            Err(format!("URL inesperada: {}", req.url))
        }
    }
}

fn temp_paths(suffix: &str) -> Paths {
    let root = std::env::temp_dir().join(format!("fogueira-test-{}-{suffix}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(root);
    paths.ensure_root().expect("cria raiz temporária");
    paths
}

#[test]
fn manifest_e_detalhes_parseiam() {
    let mock = MockHttp::new();
    let http: Rc<dyn HttpClient> = Rc::new(mock);
    let manifest = fogueira_core::minecraft::fetch_version_manifest(&http).expect("manifesto");
    assert_eq!(
        manifest
            .latest
            .as_ref()
            .and_then(|latest| latest.release.as_deref()),
        Some("1.20.1"),
        "latest guarda release/snapshot (objeto, nao string)"
    );
    let entry = manifest.find("1.20.1").expect("entrada 1.20.1");
    assert_eq!(entry.kind, "release");
    let game = FogoGame::mojang(http.clone()).expect("driver mojang");
    let plan = game.plan("1.20.1").expect("plano do driver");
    assert_eq!(plan.version_id, "1.20.1");
    assert_eq!(
        plan.main_class.as_deref(),
        Some("net.minecraft.client.main.Main")
    );
    assert_eq!(plan.java_major, Some(17));
    assert_eq!(plan.jvm_args, vec!["-Xmx2G".to_string()]);
    assert_eq!(
        plan.game_args,
        vec!["--username".to_string(), "${auth_player_name}".to_string()]
    );
}

#[test]
fn instalacao_vanilla_e_idempotente() {
    let paths = temp_paths("install");
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", uuid::Uuid::nil());
    let mock = Rc::new(MockHttp::new());
    let http: Rc<dyn HttpClient> = mock.clone();

    let installed =
        ensure_version_installed(&paths, &instance, &http, "1.20.1", &|_| {}).expect("instala");
    assert_eq!(installed.plan.version_id, "1.20.1");
    let client_jar = installed.client_jar.expect("client jar");
    assert!(client_jar.exists(), "client jar existe");
    assert_eq!(std::fs::read(&client_jar).expect("lê client"), CLIENT_BYTES);
    assert!(installed.version_json.exists(), "version json existe");
    let cache_jar = paths.versions().join("1.20.1/1.20.1.jar");
    assert!(cache_jar.exists(), "cache global tem o jar");

    let lib_path = paths.libraries().join("com/example/lib/1.0/lib-1.0.jar");
    assert!(lib_path.exists(), "library existe");
    assert_eq!(std::fs::read(&lib_path).expect("lê library"), LIB_BYTES);

    let hash_a = sha1_hex(ASSET_A);
    let asset_path = paths
        .assets()
        .join("objects")
        .join(&hash_a[..2])
        .join(&hash_a);
    assert!(asset_path.exists(), "asset existe");
    assert_eq!(sha1_file(&asset_path).expect("sha1 asset"), hash_a);

    let primeira = mock.downloads.load(Ordering::SeqCst);
    assert!(primeira > 0, "baixou arquivos na primeira vez");

    let again =
        ensure_version_installed(&paths, &instance, &http, "1.20.1", &|_| {}).expect("reinstala");
    assert_eq!(again.plan.version_id, "1.20.1");
    assert_eq!(
        mock.downloads.load(Ordering::SeqCst),
        primeira,
        "segunda instalação não baixa de novo"
    );

    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn launch_monta_args_e_classpath() {
    let paths = temp_paths("launch");
    let http: Rc<dyn HttpClient> = Rc::new(MockHttp::new());
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", uuid::Uuid::nil());
    let installed =
        ensure_version_installed(&paths, &instance, &http, "1.20.1", &|_| {}).expect("instala");
    let account = fogueira_core::accounts::Account::offline("Steve").expect("conta");
    let spec = fogueira_core::minecraft::build_launch(
        &paths,
        &instance,
        &account,
        &installed,
        std::path::PathBuf::from("java"),
        2048,
    );
    assert_eq!(spec.classpath.len(), 2, "client jar + library");
    assert!(spec.args.iter().any(|arg| arg == "-cp"));
    assert!(
        spec.args
            .iter()
            .any(|arg| arg == "net.minecraft.client.main.Main")
    );
    assert!(spec.args.iter().any(|arg| arg == "-Xmx2048M"));
    assert!(spec.args.iter().any(|arg| arg == "Steve"));
    let sep = fogueira_core::minecraft::launch::classpath_separator();
    assert!(
        spec.args.iter().any(|arg| arg.contains(sep)),
        "classpath unido com separador"
    );
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn regras_filtram_libraries_e_args() {
    struct MockRules;

    impl HttpClient for MockRules {
        fn request(&self, req: HttpRequest) -> Result<HttpResponse, String> {
            let body = if req.url.contains("version_manifest_v2") {
                r#"{"latest":{"release":"1.20.1","snapshot":"24w01a"},"versions":[{"id":"1.20.1","type":"release","url":"https://meta.test/1.20.1.json"}]}"#
            } else if req.url.contains("1.20.1.json") {
                r#"{"id":"1.20.1","name":"1.20.1","mainClass":"net.minecraft.client.main.Main","javaVersion":{"majorVersion":17},"downloads":{"client":{"url":"https://meta.test/client.jar","sha1":"abc","size":1}},"arguments":{"jvm":["sempre",{"rules":[{"action":"allow","os":{"name":"osx"}}],"value":"so-mac"},{"rules":[{"action":"allow"}],"value":"liberado"}],"game":[]},"libraries":[{"name":"g:win:1","rules":[{"action":"allow","os":{"name":"windows"}}]},{"name":"g:mac:1","rules":[{"action":"allow","os":{"name":"osx"}}]}]}"#
            } else {
                return Err(format!("URL inesperada: {}", req.url));
            };
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: body.to_string(),
            })
        }

        fn download(&self, _req: HttpRequest) -> Result<Vec<u8>, String> {
            Ok(Vec::new())
        }
    }

    let http: Rc<dyn HttpClient> = Rc::new(MockRules);
    let game = FogoGame::mojang(http).expect("driver mojang");
    let plan = game.plan("1.20.1").expect("plano do driver");
    let (os, _arch) = platform();
    let names: Vec<&str> = plan
        .libraries
        .iter()
        .map(|library| library.name.as_str())
        .collect();
    if os == "windows" {
        assert_eq!(names, vec!["g:win:1"]);
    } else if os == "osx" {
        assert_eq!(names, vec!["g:mac:1"]);
    } else {
        assert!(names.is_empty(), "sem libraries neste SO: {names:?}");
    }
    assert!(plan.jvm_args.contains(&"sempre".to_string()));
    assert!(plan.jvm_args.contains(&"liberado".to_string()));
    assert_eq!(
        plan.jvm_args.contains(&"so-mac".to_string()),
        os == "osx",
        "arg só-mac só entra no macOS"
    );
}

fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write as _;
    let mut buf = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut buf);
        let mut writer = zip::ZipWriter::new(cursor);
        for (name, content) in entries {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .expect("inicia arquivo no zip");
            writer.write_all(content).expect("escreve arquivo no zip");
        }
        writer.finish().expect("finaliza zip");
    }
    buf
}

struct MockNativesHttp {
    manifest_json: String,
    version_json: String,
    natives_zip: Vec<u8>,
    natives_downloads: AtomicUsize,
}

impl MockNativesHttp {
    fn new() -> Self {
        let natives_zip = make_zip(&[
            ("libfoo.dll", b"native-lib"),
            ("META-INF/skip.txt", b"skip-me"),
        ]);
        let client_hash = sha1_hex(CLIENT_BYTES);
        let natives_hash = sha1_hex(&natives_zip);
        let os_key = platform().0;
        let version_json = format!(
            r#"{{"id":"1.20.1","name":"1.20.1","mainClass":"net.minecraft.client.main.Main","javaVersion":{{"majorVersion":17}},"downloads":{{"client":{{"url":"https://meta.test/client.jar","sha1":"{client_hash}","size":{}}}}},"libraries":[{{"name":"com.example:natives:1.0","natives":{{"{os_key}":"natives-test"}},"downloads":{{"classifiers":{{"natives-test":{{"url":"https://meta.test/natives.zip","sha1":"{natives_hash}","size":{},"path":"com/example/natives/1.0/natives-1.0-natives-test.jar"}}}}}}}}]}}"#,
            CLIENT_BYTES.len(),
            natives_zip.len()
        );
        let version_hash = sha1_hex(version_json.as_bytes());
        let manifest_json = format!(
            r#"{{"latest":{{"release":"1.20.1","snapshot":"24w01a"}},"versions":[{{"id":"1.20.1","type":"release","url":"https://meta.test/1.20.1.json","sha1":"{version_hash}"}}]}}"#
        );
        Self {
            manifest_json,
            version_json,
            natives_zip,
            natives_downloads: AtomicUsize::new(0),
        }
    }
}

impl HttpClient for MockNativesHttp {
    fn request(&self, req: HttpRequest) -> Result<HttpResponse, String> {
        let body = if req.url.contains("version_manifest_v2") {
            self.manifest_json.clone()
        } else if req.url.contains("1.20.1.json") {
            self.version_json.clone()
        } else {
            return Err(format!("URL inesperada: {}", req.url));
        };
        Ok(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body,
        })
    }

    fn download(&self, req: HttpRequest) -> Result<Vec<u8>, String> {
        if req.url.contains("client.jar") {
            Ok(CLIENT_BYTES.to_vec())
        } else if req.url.contains("natives.zip") {
            self.natives_downloads.fetch_add(1, Ordering::SeqCst);
            Ok(self.natives_zip.clone())
        } else {
            Err(format!("URL inesperada: {}", req.url))
        }
    }
}

#[test]
fn cache_mantem_tres_versoes() {
    let paths = temp_paths("cache-limit");
    let root = paths.versions();
    for id in ["v1", "v2", "v3", "v4"] {
        let dir = root.join(id);
        std::fs::create_dir_all(&dir).expect("cria versão");
        std::fs::write(dir.join(format!("{id}.jar")), b"x").expect("escreve jar");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    fogueira_core::minecraft::enforce_version_cache_limit(&paths, "v4");
    assert!(!root.join("v1").exists(), "mais antiga expulsa");
    assert!(root.join("v2").exists());
    assert!(root.join("v4").exists(), "versão em uso mantida");
    let count = std::fs::read_dir(&root).expect("lê cache").count();
    assert_eq!(count, 3);
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn natives_extraem_e_sao_idempotentes() {
    let paths = temp_paths("natives");
    let mock = Rc::new(MockNativesHttp::new());
    let http: Rc<dyn HttpClient> = mock.clone();
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", uuid::Uuid::nil());
    let installed = ensure_version_installed(&paths, &instance, &http, "1.20.1", &|_| {})
        .expect("instala base");
    let natives_dir = ensure_natives_installed(&paths, &instance, &installed, &http, &|_| {})
        .expect("instala natives");
    assert_eq!(
        std::fs::read(natives_dir.join("libfoo.dll")).expect("lê lib nativa"),
        b"native-lib"
    );
    assert!(
        !natives_dir.join("META-INF/skip.txt").exists(),
        "META-INF ignorado"
    );

    let again = ensure_natives_installed(&paths, &instance, &installed, &http, &|_| {})
        .expect("segunda vez");
    assert_eq!(again, natives_dir);
    assert_eq!(
        mock.natives_downloads.load(Ordering::SeqCst),
        1,
        "natives baixados uma só vez"
    );

    let _ = std::fs::remove_dir_all(paths.root());
}
