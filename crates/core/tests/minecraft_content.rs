//! Conteúdo de instância (modpack + instalação de conteúdo com a pasta
//! do loader efetivo), separado de `minecraft_install.rs` por tema.

use std::rc::Rc;

use fogueira_core::http::{HttpClient, HttpRequest, HttpResponse, sha1_hex};
use fogueira_core::paths::Paths;
use fogueira_core::sources::{ContentKind, VersionFile};

fn temp_paths(suffix: &str) -> Paths {
    let root = std::env::temp_dir().join(format!("fogueira-test-{}-{suffix}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(root);
    paths.ensure_root().expect("cria raiz temporária");
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    paths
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
