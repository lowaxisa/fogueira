//! Testes da gestão de conteúdo instalado (scan, alternar/excluir).

use std::io::Write as _;

use fogueira_core::content::index::{ContentEntry, load_index, record_install};
use fogueira_core::content::manage::{delete_content, delete_content_file, toggle_content};
use fogueira_core::content::scan::scan_installed;
use fogueira_core::instance::{Instance, LoaderRef};
use fogueira_core::loaders::ContentPaths;
use fogueira_core::paths::Paths;

fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut buf);
        let mut writer = zip::ZipWriter::new(cursor);
        for (name, content) in entries {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .expect("inicia arquivo");
            writer.write_all(content).expect("escreve arquivo");
        }
        writer.finish().expect("finaliza");
    }
    buf
}

fn temp_paths(suffix: &str) -> Paths {
    let root = std::env::temp_dir().join(format!(
        "fogueira-content-test-{}-{suffix}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(root);
    paths.ensure_root().expect("cria raiz");
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    paths
}

fn test_content_paths() -> ContentPaths {
    ContentPaths {
        mods: "mods".to_string(),
        resourcepacks: "resourcepacks".to_string(),
        shaderpacks: "shaderpacks".to_string(),
        datapacks: "datapacks".to_string(),
    }
}

fn mod_jar(range: &str) -> Vec<u8> {
    let json = format!(
        r#"{{"id":"meu-mod","name":"Meu Mod","version":"1.0","depends":{{"minecraft":"{range}","fabricloader":">=0.15"}}}}"#
    );
    make_zip(&[("fabric.mod.json", json.as_bytes())])
}

#[test]
fn scan_toggle_and_delete() {
    let paths = temp_paths("scan");
    let mut instance = Instance::new("Teste", "1.20.1", "tester");
    instance.loader = LoaderRef::parse("fabric:0.16.0").expect("loader");
    instance.save(&paths).expect("salva instância");

    let mods_dir = instance.game_dir(&paths).join("mods");
    std::fs::create_dir_all(&mods_dir).expect("cria mods");
    let good = mods_dir.join("good.jar");
    let bad = mods_dir.join("bad.jar");
    std::fs::write(&good, mod_jar("[1.20,1.21)")).expect("escreve good");
    std::fs::write(&bad, mod_jar("[1.19,1.20)")).expect("escreve bad");
    for filename in ["good.jar", "bad.jar"] {
        record_install(
            &instance.dir(&paths),
            ContentEntry {
                source: Some("modrinth".to_string()),
                project_id: Some("proj".to_string()),
                version_id: Some("v1".to_string()),
                filename: filename.to_string(),
                sha1: None,
                enabled: true,
                kind: "mod".to_string(),
                name: filename.to_string(),
            },
        )
        .expect("registra no índice");
    }

    let scanned = scan_installed(&paths, &instance, &test_content_paths()).expect("digitaliza");
    assert_eq!(scanned.len(), 2, "dois mods encontrados: {scanned:?}");
    assert!(scanned.iter().all(|item| item.enabled));

    let good_item = scanned
        .iter()
        .find(|item| item.base_filename == "good.jar")
        .expect("item good")
        .clone();
    assert!(
        !toggle_content(&paths, &instance, &good_item).expect("desativa"),
        "toggle desliga"
    );
    assert!(mods_dir.join("good.jar.disabled").exists());

    let rescanned = scan_installed(&paths, &instance, &test_content_paths()).expect("redigitaliza");
    let good_item = rescanned
        .iter()
        .find(|item| item.base_filename == "good.jar")
        .expect("item good desativado")
        .clone();
    assert!(!good_item.enabled);
    assert!(toggle_content(&paths, &instance, &good_item).expect("reativa"));
    assert!(good.exists(), "reativado volta ao nome normal");

    let final_scan =
        scan_installed(&paths, &instance, &test_content_paths()).expect("redigitaliza final");
    let good_item = final_scan
        .iter()
        .find(|item| item.base_filename == "good.jar")
        .expect("item good reativado")
        .clone();
    delete_content(&paths, &instance, &good_item).expect("exclui");
    assert!(!good.exists());
    let index = load_index(&instance.dir(&paths));
    assert!(index.iter().all(|e| e.filename != "good.jar"));

    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn delete_content_file_keeps_the_index_entry() {
    let paths = temp_paths("file-only");
    let mut instance = Instance::new("Teste", "1.20.1", "tester");
    instance.save(&paths).expect("salva instância");
    let mods_dir = instance.game_dir(&paths).join("mods");
    std::fs::create_dir_all(&mods_dir).expect("cria mods");
    std::fs::write(mods_dir.join("old.jar.disabled"), mod_jar("[1.20,1.21)")).expect("escreve mod");
    record_install(
        &instance.dir(&paths),
        ContentEntry {
            source: Some("modrinth".to_string()),
            project_id: Some("proj".to_string()),
            version_id: Some("v2".to_string()),
            filename: "old.jar".to_string(),
            sha1: None,
            enabled: true,
            kind: "mod".to_string(),
            name: "old".to_string(),
        },
    )
    .expect("registra versão nova");
    let item = scan_installed(&paths, &instance, &test_content_paths())
        .expect("digitaliza")
        .into_iter()
        .find(|item| item.base_filename == "old.jar")
        .expect("item antigo");
    delete_content_file(&paths, &instance, &item).expect("remove só o arquivo antigo");
    assert!(!mods_dir.join("old.jar.disabled").exists());
    let index = load_index(&instance.dir(&paths));
    assert!(
        index
            .iter()
            .any(|entry| entry.version_id.as_deref() == Some("v2")),
        "a entrada nova do índice sobrevive: {index:?}"
    );
    let _ = std::fs::remove_dir_all(paths.root());
}
