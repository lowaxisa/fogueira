//! Testes de integração da instalação vanilla (sem rede real).

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fogueira_core::http::{HttpClient, HttpRequest, HttpResponse, sha1_file, sha1_hex};
use fogueira_core::minecraft::game::platform;
use fogueira_core::minecraft::{FogoGame, ensure_natives_installed, ensure_version_installed};
use fogueira_core::paths::Paths;
use fogueira_core::sources::{ContentKind, VersionFile};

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
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    paths
}

#[test]
fn manifest_e_detalhes_parseiam() {
    let http: Rc<dyn HttpClient> = Rc::new(MockHttp::new());
    let driver_paths = temp_paths("manifest-driver");
    let registry = fogueira_core::drivers::DriverRegistry::load(&driver_paths, http)
        .expect("carrega registro");
    let game = FogoGame::new(registry.by_id("mojang").expect("driver mojang"));
    let plan = game.plan("1.20.1").expect("plano do driver");
    assert_eq!(plan.version_id, "1.20.1");
    assert_eq!(
        plan.main_class.as_deref(),
        Some("net.minecraft.client.main.Main")
    );
    assert_eq!(plan.java_major, Some(17));
    assert!(
        plan.jvm_args.is_empty() && plan.game_args.is_empty(),
        "download não emite args"
    );
    // Args são do loader de init (vanilla), não do download.
    let vanilla = fogueira_core::loaders::FogoLoader::new(
        registry.by_id("vanilla").expect("driver vanilla (load)"),
    );
    let init = vanilla.plan("1.20.1", "1.20.1").expect("plano de init");
    assert_eq!(init.jvm_args, vec!["-Xmx2G".to_string()]);
    assert_eq!(
        init.game_args,
        vec!["--username".to_string(), "${auth_player_name}".to_string()]
    );
    assert_eq!(init.java_major, Some(17));
}

#[test]
fn instalacao_vanilla_e_idempotente() {
    let paths = temp_paths("install");
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", "tester");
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
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", "tester");
    let installed =
        ensure_version_installed(&paths, &instance, &http, "1.20.1", &|_| {}).expect("instala");
    let account = fogueira_core::accounts::Account::offline("Steve").expect("conta");
    let registry = fogueira_core::drivers::DriverRegistry::load(&paths, http.clone())
        .expect("carrega registro");
    let vanilla =
        fogueira_core::loaders::FogoLoader::new(registry.by_id("vanilla").expect("loader vanilla"));
    let init_plan = vanilla
        .plan("1.20.1", "1.20.1")
        .expect("plano de init vanilla");
    let spec = fogueira_core::minecraft::build_launch(
        &paths,
        &instance,
        &account,
        &installed,
        Some(&init_plan),
        std::path::PathBuf::from("java"),
        &["-Xms2048M".to_string(), "-Xmx2048M".to_string()],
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
    let driver_paths = temp_paths("regras-driver");
    fogueira_core::boot::ensure_defaults(&driver_paths).expect("semeia defaults");
    let registry = fogueira_core::drivers::DriverRegistry::load(&driver_paths, http)
        .expect("carrega registro");
    let game = FogoGame::new(registry.by_id("mojang").expect("driver mojang"));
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
    // Rules de args agora vivem no loader de init (vanilla).
    let vanilla =
        fogueira_core::loaders::FogoLoader::new(registry.by_id("vanilla").expect("driver vanilla"));
    let init = vanilla.plan("1.20.1", "1.20.1").expect("plano de init");
    assert!(init.jvm_args.contains(&"sempre".to_string()));
    assert!(init.jvm_args.contains(&"liberado".to_string()));
    assert_eq!(
        init.jvm_args.contains(&"so-mac".to_string()),
        os == "osx",
        "arg só-mac só entra no macOS"
    );
}

#[test]
fn legado_usa_minecraft_arguments() {
    struct MockLegacy;

    impl HttpClient for MockLegacy {
        fn request(&self, req: HttpRequest) -> Result<HttpResponse, String> {
            let body = if req.url.contains("version_manifest_v2") {
                r#"{"latest":{"release":"1.12.2","snapshot":"x"},"versions":[{"id":"1.12.2","type":"release","url":"https://meta.test/1.12.2.json"}]}"#
            } else if req.url.contains("1.12.2.json") {
                // Formato pré-1.13: sem `arguments`, com a string legada
                // (espaço duplo incluído de propósito: token vazio é pulado).
                r#"{"id":"1.12.2","name":"1.12.2","mainClass":"net.minecraft.client.main.Main","minecraftArguments":"--username ${auth_player_name}  --gameDir ${game_directory}","downloads":{"client":{"url":"https://meta.test/client.jar","sha1":"abc","size":1}},"libraries":[]}"#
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

    let http: Rc<dyn HttpClient> = Rc::new(MockLegacy);
    let driver_paths = temp_paths("legado-driver");
    fogueira_core::boot::ensure_defaults(&driver_paths).expect("semeia defaults");
    let registry = fogueira_core::drivers::DriverRegistry::load(&driver_paths, http)
        .expect("carrega registro");
    let game = FogoGame::new(registry.by_id("mojang").expect("driver mojang"));
    let plan = game.plan("1.12.2").expect("plano legado");
    assert!(plan.game_args.is_empty(), "download não emite args");
    // Args legados são do loader de init (vanilla).
    let vanilla =
        fogueira_core::loaders::FogoLoader::new(registry.by_id("vanilla").expect("driver vanilla"));
    let init = vanilla
        .plan("1.12.2", "1.12.2")
        .expect("plano de init legado");
    assert_eq!(
        init.game_args,
        vec![
            "--username".to_string(),
            "${auth_player_name}".to_string(),
            "--gameDir".to_string(),
            "${game_directory}".to_string()
        ]
    );
    assert_eq!(
        init.jvm_args,
        vec!["-Djava.library.path=${natives_directory}".to_string()],
        "o loader declara o natives no plano legado (sem manifesto JVM)"
    );
}

/// Regressão do erro crítico da release 0.1.0: o CurlClient montava
/// `--proto =http:https` (dois-pontos), o que fazia o curl sair com código 2
/// em toda requisição — o sintoma aparecia como erro do driver `mojang`
/// (game_versions/game_plan). O teste unitário em `http::curl` cobre a
/// sintaxe; este cobre o driver real de ponta a ponta (rede real).
#[test]
#[ignore = "rede real: usa a API da Mojang via curl do sistema"]
fn live_mojang_versions_e_plano() {
    let paths = temp_paths("live-mojang");
    let http = fogueira_core::http::default_client();
    let registry = fogueira_core::drivers::DriverRegistry::load(&paths, http.clone())
        .expect("carrega registro");
    let game = FogoGame::new(registry.by_id("mojang").expect("driver mojang"));
    let versions = game.versions().expect("game_versions live");
    assert!(!versions.is_empty(), "manifesto vazio");
    let latest = &versions[0];
    let plan = game.plan(&latest.id).expect("game_plan live");
    assert_eq!(plan.version_id, latest.id);
    assert!(plan.main_class.is_some(), "mainClass presente");
    assert!(plan.client.is_some(), "client presente");
    assert!(plan.asset_index.is_some(), "assetIndex presente");
    assert!(!plan.game_args.is_empty(), "game args presentes");
    let _ = std::fs::remove_dir_all(paths.root());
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
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", "tester");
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

struct MockContent {
    mrpack_zip: Vec<u8>,
}

impl HttpClient for MockContent {
    fn request(&self, _req: HttpRequest) -> Result<HttpResponse, String> {
        Err("sem rede nos testes de conteúdo".to_string())
    }

    fn download(&self, req: HttpRequest) -> Result<Vec<u8>, String> {
        if req.url.contains("pack.mrpack") {
            Ok(self.mrpack_zip.clone())
        } else if req.url.contains("a.jar") {
            Ok(b"jar-bytes".to_vec())
        } else if req.url.contains("mod.jar") {
            Ok(b"mod-bytes".to_vec())
        } else {
            Err(format!("URL inesperada: {}", req.url))
        }
    }
}

#[test]
fn conteudo_vai_para_a_pasta_do_loader() {
    let paths = temp_paths("content-loader");
    let loaders_dir = paths.drivers_dir().join("load");
    std::fs::create_dir_all(&loaders_dir).expect("cria loaders");
    std::fs::write(
        loaders_dir.join("custom-test.f"),
        r#"
function meta()
  return { id = "custom-test", name = "Custom Test",
           capabilities = ["loader"] }
end

function content_paths(ctx)
  return { mod = "custom-mods", resourcepack = "packs",
           shader = "shaders", datapack = "datapacks" }
end
"#,
    )
    .expect("escreve driver customizado");

    let http: Rc<dyn HttpClient> = Rc::new(MockContent {
        mrpack_zip: Vec::new(),
    });
    let registry = fogueira_core::drivers::DriverRegistry::load(&paths, http.clone())
        .expect("carrega registro");
    let driver = registry.by_id("custom-test").expect("driver customizado");
    let loader = fogueira_core::loaders::FogoLoader::new(driver);
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", "tester");
    let file = VersionFile {
        url: "https://example.test/mod.jar".to_string(),
        filename: "mod.jar".to_string(),
        sha1: Some(sha1_hex(b"mod-bytes")),
        sha512: None,
        size: 9,
        primary: true,
    };
    let dest = fogueira_core::content::install_content_file(
        &paths,
        &instance,
        &http,
        Some(&loader),
        ContentKind::Mod,
        &file,
        Some(&fogueira_core::content::index::ContentEntry {
            source: Some("test-source".to_string()),
            project_id: Some("proj-1".to_string()),
            version_id: Some("v1".to_string()),
            filename: "mod.jar".to_string(),
            sha1: Some(sha1_hex(b"mod-bytes")),
            enabled: true,
            kind: "mod".to_string(),
            name: "Mod Teste".to_string(),
        }),
        &|_| {},
    )
    .expect("instala mod");
    assert!(
        dest.ends_with("custom-mods/mod.jar"),
        "destino do loader: {dest:?}"
    );
    assert_eq!(std::fs::read(&dest).expect("lê mod"), b"mod-bytes");
    let entries = fogueira_core::content::index::load_index(&instance.dir(&paths));
    assert_eq!(entries.len(), 1, "proveniência registrada no índice");
    assert_eq!(entries[0].project_id.as_deref(), Some("proj-1"));
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn modpack_instala_arquivos_e_overrides() {
    let jar_bytes: &[u8] = b"jar-bytes";
    let jar_hash = sha1_hex(jar_bytes);
    let index_json = format!(
        r#"{{"name":"Pack Teste","dependencies":{{"minecraft":"1.20.1","fabric-loader":"0.16.0"}},"files":[{{"path":"mods/a.jar","hashes":{{"sha1":"{jar_hash}"}},"downloads":["https://example.test/a.jar"],"fileSize":9}}]}}"#
    );
    let mrpack_zip = make_zip(&[
        ("modrinth.index.json", index_json.as_bytes()),
        ("overrides/config/x.cfg", b"cfg-bytes"),
    ]);
    let mrpack_hash = sha1_hex(&mrpack_zip);

    let paths = temp_paths("modpack");
    let http: Rc<dyn HttpClient> = Rc::new(MockContent { mrpack_zip });
    let instance = fogueira_core::content::install_modpack(
        &paths,
        "tester",
        &http,
        "https://example.test/pack.mrpack",
        Some(&mrpack_hash),
        "Pack",
        Some("test-source"),
        &|_| {},
    )
    .expect("instala modpack");
    assert_eq!(instance.game_version, "1.20.1");
    assert_eq!(instance.loader.kind, "fabric");
    assert_eq!(instance.loader.version.as_deref(), Some("0.16.0"));
    let game_dir = instance.game_dir(&paths);
    assert_eq!(
        std::fs::read(game_dir.join("mods/a.jar")).expect("lê jar do pack"),
        jar_bytes
    );
    assert_eq!(
        std::fs::read(game_dir.join("config/x.cfg")).expect("lê override"),
        b"cfg-bytes"
    );
    let entries = fogueira_core::content::index::load_index(&instance.dir(&paths));
    assert_eq!(entries.len(), 1, "arquivo do pack com proveniência");
    assert_eq!(entries[0].source.as_deref(), Some("test-source"));
    assert_eq!(entries[0].filename, "a.jar");
    assert_eq!(entries[0].kind, "mod");
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn conteudo_rejeita_filename_com_traversal() {
    let paths = temp_paths("content-traversal");
    let http: Rc<dyn HttpClient> = Rc::new(MockContent {
        mrpack_zip: Vec::new(),
    });
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", "tester");
    let file = VersionFile {
        url: "https://example.test/mod.jar".to_string(),
        filename: "../evil.jar".to_string(),
        sha1: Some(sha1_hex(b"mod-bytes")),
        sha512: None,
        size: 9,
        primary: true,
    };
    let result = fogueira_core::content::install_content_file(
        &paths,
        &instance,
        &http,
        None,
        ContentKind::Mod,
        &file,
        None,
        &|_| {},
    );
    assert!(result.is_err(), "filename com .. deve ser rejeitado");
    let escaped = instance
        .game_dir(&paths)
        .parent()
        .expect("pai")
        .join("evil.jar");
    assert!(!escaped.exists(), "nada pode escapar do game dir");
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn modpack_rejeita_path_com_traversal() {
    let jar_bytes: &[u8] = b"jar-bytes";
    let jar_hash = sha1_hex(jar_bytes);
    let index_json = format!(
        r#"{{"name":"Pack Malicioso","dependencies":{{"minecraft":"1.20.1"}},"files":[{{"path":"../evil.jar","hashes":{{"sha1":"{jar_hash}"}},"downloads":["https://example.test/a.jar"],"fileSize":9}}]}}"#
    );
    let mrpack_zip = make_zip(&[("modrinth.index.json", index_json.as_bytes())]);
    let mrpack_hash = sha1_hex(&mrpack_zip);

    let paths = temp_paths("modpack-traversal");
    let http: Rc<dyn HttpClient> = Rc::new(MockContent { mrpack_zip });
    let result = fogueira_core::content::install_modpack(
        &paths,
        "tester",
        &http,
        "https://example.test/pack.mrpack",
        Some(&mrpack_hash),
        "Pack",
        None,
        &|_| {},
    );
    assert!(result.is_err(), "path com .. deve ser rejeitado");
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn driver_fabric_monta_plano() {
    struct MockFabric;

    impl HttpClient for MockFabric {
        fn request(&self, req: HttpRequest) -> Result<HttpResponse, String> {
            let body = if req.url.contains("/profile/json") {
                r#"{"id":"1.20.1","inheritsFrom":"1.20.1","mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient","libraries":[{"name":"net.fabricmc:fabric-loader:0.16.0","downloads":{"artifact":{"url":"https://example.test/loader.jar","sha1":"abc","path":"net/fabricmc/fabric-loader/0.16.0/fabric-loader-0.16.0.jar"}}},{"name":"org.ow2.asm:asm:9.10.1","url":"https://example.test/maven/","sha1":"def"},{"name":"g:maconly:1","rules":[{"action":"allow","os":{"name":"osx"}}],"downloads":{"artifact":{"url":"https://example.test/no.jar","sha1":"x","path":"g/no.jar"}}}],"arguments":{"jvm":[],"game":[]}}"#
            } else if req.url.contains("meta.fabricmc.net/v2/versions/loader") {
                r#"[{"version":"0.16.0","stable":true},{"version":"0.15.0","stable":false}]"#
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

    let http: Rc<dyn HttpClient> = Rc::new(MockFabric);
    let driver_paths = temp_paths("fabric-driver");
    fogueira_core::boot::ensure_defaults(&driver_paths).expect("semeia defaults");
    let registry = fogueira_core::drivers::DriverRegistry::load(&driver_paths, http)
        .expect("carrega registro");
    let driver =
        fogueira_core::loaders::FogoLoader::new(registry.by_id("fabric").expect("driver fabric"));
    let versions = driver.versions("1.20.1").expect("versões do loader");
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].version_id, "0.16.0");
    assert!(versions[0].stable);
    let plan = driver.plan("1.20.1", "0.16.0").expect("plano fabric");
    assert_eq!(
        plan.main_class.as_deref(),
        Some("net.fabricmc.loader.impl.launch.knot.KnotClient")
    );
    assert!(
        plan.libraries
            .iter()
            .any(|library| library.name == "net.fabricmc:fabric-loader:0.16.0")
    );
    let asm = plan
        .libraries
        .iter()
        .find(|library| library.name == "org.ow2.asm:asm:9.10.1")
        .expect("library plana convertida");
    assert_eq!(
        asm.url,
        "https://example.test/maven/org/ow2/asm/asm/9.10.1/asm-9.10.1.jar"
    );
    if platform().0 != "osx" {
        assert!(
            !plan
                .libraries
                .iter()
                .any(|library| library.name == "g:maconly:1"),
            "rules filtram lib de outro SO"
        );
    }
}

#[test]
fn driver_forge_monta_plano() {
    let installer_zip = make_zip(&[
        (
            "install_profile.json",
            br#"{"processors":[{"jar":"net.minecraftforge:forge:1.20.1-47.2.0:installer","classpath":["org.ow2.asm:asm:9.7"],"args":["--arg","{minecraft}"],"sides":["client"],"outputs":{}}],"data":{"{minecraft}":{"client":"libraries/net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-client.jar"}}}"#,
        ),
        (
            "version.json",
            br#"{"id":"1.20.1","mainClass":"cpw.mods.bootstraplauncher.BootstrapLauncher","javaVersion":{"majorVersion":17},"downloads":{},"arguments":{"jvm":[],"game":[]},"libraries":[{"name":"net.minecraftforge:forge:1.20.1-47.2.0","downloads":{"artifact":{"url":"https://example.test/forge.jar","sha1":"abc","path":"net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0.jar"}}}]}"#,
        ),
    ]);

    struct MockForge {
        installer_zip: Vec<u8>,
    }

    impl HttpClient for MockForge {
        fn request(&self, req: HttpRequest) -> Result<HttpResponse, String> {
            if !req.url.contains("promotions_slim") {
                return Err(format!("URL inesperada: {}", req.url));
            }
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: r#"{"promos":{"1.20.1-latest":"47.2.0","1.20.1-recommended":"47.2.0"}}"#
                    .to_string(),
            })
        }

        fn download(&self, req: HttpRequest) -> Result<Vec<u8>, String> {
            if req.url.contains("-installer.jar") {
                Ok(self.installer_zip.clone())
            } else {
                Err(format!("URL inesperada: {}", req.url))
            }
        }
    }

    let http: Rc<dyn HttpClient> = Rc::new(MockForge { installer_zip });
    let driver_paths = temp_paths("forge-driver");
    fogueira_core::boot::ensure_defaults(&driver_paths).expect("semeia defaults");
    let registry = fogueira_core::drivers::DriverRegistry::load(&driver_paths, http)
        .expect("carrega registro");
    let driver =
        fogueira_core::loaders::FogoLoader::new(registry.by_id("forge").expect("driver forge"));
    let versions = driver.versions("1.20.1").expect("versões do loader");
    assert_eq!(versions.len(), 2);
    assert!(versions.iter().any(|version| version.stable));
    let plan = driver.plan("1.20.1", "47.2.0").expect("plano forge");
    assert_eq!(
        plan.main_class.as_deref(),
        Some("cpw.mods.bootstraplauncher.BootstrapLauncher")
    );
    assert_eq!(plan.libraries.len(), 1);
    assert_eq!(plan.processors.len(), 1);
    assert!(plan.processors[0].main.ends_with("installer.jar"));
    assert_eq!(plan.processors[0].sides, vec!["client".to_string()]);
    assert!(
        plan.files
            .iter()
            .any(|file| file.path.ends_with("installer.jar"))
    );
}

#[test]
fn launch_com_loader_mescla_classpath_e_args() {
    let paths = temp_paths("merge");
    let http: Rc<dyn HttpClient> = Rc::new(MockHttp::new());
    let instance = fogueira_core::instance::Instance::new("Teste", "1.20.1", "tester");
    let installed =
        ensure_version_installed(&paths, &instance, &http, "1.20.1", &|_| {}).expect("instala");
    let account = fogueira_core::accounts::Account::offline("Steve").expect("conta");
    let loader = fogueira_core::loaders::LoaderPlan {
        main_class: Some("net.fabricmc.loader.impl.launch.knot.KnotClient".to_string()),
        libraries: vec![fogueira_core::loaders::LoaderLibrary {
            name: "net.fabricmc:fabric-loader:0.16.0".to_string(),
            url: "https://example.test/loader.jar".to_string(),
            sha1: None,
            path: None,
        }],
        game_args: vec!["--fabric".to_string()],
        ..Default::default()
    };
    let spec = fogueira_core::minecraft::build_launch(
        &paths,
        &instance,
        &account,
        &installed,
        Some(&loader),
        std::path::PathBuf::from("java"),
        &[],
    );
    assert!(
        spec.classpath
            .iter()
            .any(|path| path.to_string_lossy().contains("fabric-loader-0.16.0.jar")),
        "classpath inclui a library do loader: {:?}",
        spec.classpath
    );
    assert!(
        spec.args
            .iter()
            .any(|arg| arg == "net.fabricmc.loader.impl.launch.knot.KnotClient")
    );
    assert!(spec.args.iter().any(|arg| arg == "--fabric"));
    let _ = std::fs::remove_dir_all(paths.root());
}
