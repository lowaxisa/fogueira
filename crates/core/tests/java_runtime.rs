//! Testes de integração do runtime gerenciado (sem rede real).

use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fogueira_core::fogo::value::Value;
use fogueira_core::http::{HttpClient, HttpRequest, HttpResponse, sha256_hex};
use fogueira_core::java::{FogoRuntime, RuntimeCandidate, ensure_java, ensure_runtime};
use fogueira_core::paths::Paths;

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

struct MockRuntimeHttp {
    zip_bytes: Vec<u8>,
    adoptium_json: String,
    downloads: AtomicUsize,
}

impl MockRuntimeHttp {
    fn new() -> Self {
        let zip_bytes = make_zip(&[
            ("jdk-21/bin/java.exe", b"fake-java"),
            ("jdk-21/bin/java", b"fake-java"),
        ]);
        let checksum = sha256_hex(&zip_bytes);
        let adoptium_json = format!(
            r#"[{{"version_data":{{"semver":"21.0.3+9"}},"binaries":[{{"package":{{"link":"https://example.test/jdk.zip","checksum":"{checksum}","size":1234,"name":"jdk.zip"}}}}]}}]"#
        );
        Self {
            zip_bytes,
            adoptium_json,
            downloads: AtomicUsize::new(0),
        }
    }
}

impl HttpClient for MockRuntimeHttp {
    fn request(&self, req: HttpRequest) -> Result<HttpResponse, String> {
        if !req.url.contains("adoptium") {
            return Err(format!("URL inesperada: {}", req.url));
        }
        Ok(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: self.adoptium_json.clone(),
        })
    }

    fn download(&self, req: HttpRequest) -> Result<Vec<u8>, String> {
        if !req.url.contains("jdk.zip") {
            return Err(format!("URL inesperada: {}", req.url));
        }
        self.downloads.fetch_add(1, Ordering::SeqCst);
        Ok(self.zip_bytes.clone())
    }
}

#[test]
fn flags_come_from_runtime_driver() {
    // A política de flags (Aikar + heap) é literal do driver temurin.f —
    // o núcleo não fixa nem substitui nenhum argumento Java.
    let root = std::env::temp_dir().join(format!("fogueira-runtime-flags-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    let http: Rc<dyn HttpClient> = Rc::new(MockRuntimeHttp::new());
    let registry =
        fogueira_core::drivers::DriverRegistry::load(&paths, http).expect("carrega registro");
    // Flags vêm do par `load` do temurin (find = download, load = flags),
    // emparelhado pelo id — o núcleo não fixa nenhum argumento Java.
    let runtime = FogoRuntime::new(
        registry
            .java_load_driver("temurin")
            .expect("driver load do runtime"),
    );
    let flags = runtime.flags(17).expect("flags do driver");
    assert!(flagscontains(&flags, "-Xms2G"));
    assert!(flagscontains(&flags, "-Xmx2G"));
    assert!(flagscontains(&flags, "-XX:+UseG1GC"));
    assert!(flagscontains(&flags, "-XX:G1HeapRegionSize=8M"));

    let old = runtime.flags(7).expect("flags antigas");
    assert_eq!(old, vec!["-Xms2G".to_string(), "-Xmx2G".to_string()]);

    let _ = std::fs::remove_dir_all(&root);
}

fn flagscontains(flags: &[String], want: &str) -> bool {
    flags.iter().any(|flag| flag == want)
}

#[test]
fn temurin_driver_parses_candidates() {
    let http: Rc<dyn HttpClient> = Rc::new(MockRuntimeHttp::new());
    let root = std::env::temp_dir().join(format!("fogueira-runtime-driver-{}", std::process::id()));
    let paths = Paths::with_root(&root);
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    let registry =
        fogueira_core::drivers::DriverRegistry::load(&paths, http).expect("carrega registro");
    let runtime = FogoRuntime::new(registry.by_id("temurin").expect("driver temurin"));
    let candidates = runtime.versions("windows", "x64", 21).expect("versões");
    assert_eq!(candidates.len(), 1);
    let candidate = &candidates[0];
    assert_eq!(candidate.id, "temurin-21.0.3+9");
    assert_eq!(candidate.version, "21.0.3+9");
    assert_eq!(candidate.url, "https://example.test/jdk.zip");
    assert_eq!(candidate.archive, "zip");
    assert!(candidate.sha256.is_some());
}

#[test]
fn runtime_driver_parses_java_major() {
    // O major vem do driver detector (`java_major`): o esquema legado
    // "1.8" → 8 mora no `.f`, não no núcleo.
    let root = std::env::temp_dir().join(format!("fogueira-runtime-major-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    let http: Rc<dyn HttpClient> = Rc::new(MockRuntimeHttp::new());
    let registry =
        fogueira_core::drivers::DriverRegistry::load(&paths, http).expect("carrega registro");
    let detector = registry
        .default_java_detector()
        .expect("driver detector genérico");

    let cases: &[(&str, Option<f64>)] = &[
        ("java version \"1.8.0_392\"", Some(8.0)),
        ("openjdk version \"17.0.9\" 2023-10-17", Some(17.0)),
        ("openjdk version \"21\" 2023-09-19", Some(21.0)),
        (
            "Picked up JAVA_TOOL_OPTIONS: -Xmx1G\nopenjdk version \"11.0.2\"",
            Some(11.0),
        ),
        ("sem versão nenhuma aqui", None),
        ("", None),
    ];
    for (output, want) in cases {
        let mut ctx = std::collections::HashMap::new();
        ctx.insert("output".to_string(), Value::str(output.to_string()));
        let value = detector
            .call("java_major", Value::map(ctx))
            .expect("chama java_major");
        match (value, want) {
            (Value::Number(n), Some(want)) => {
                assert_eq!(n, *want, "major de {output:?}");
            }
            (Value::Nil, None) => {}
            (other, want) => {
                panic!("major inesperado para {output:?}: {other:?} (queria {want:?})")
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn provider_without_runtime_versions_falls_back_to_download_driver() {
    // generic_runner tem a capacidade `runtime`, mas é o lado load (flags/
    // detecção): não pode ser escolhido como provedor de download.
    let root = std::env::temp_dir().join(format!("fogueira-runtime-select-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    let http: Rc<dyn HttpClient> = Rc::new(MockRuntimeHttp::new());
    let exe = ensure_java(&paths, &http, 21, Some("generic_runner"))
        .expect("cai no driver temurin, que declara runtime_versions");
    assert!(exe.is_file(), "JVM extraída: {}", exe.display());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ensure_runtime_extracts_and_is_idempotent() {
    let root = std::env::temp_dir().join(format!("fogueira-java-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(root);
    paths.ensure_root().expect("cria raiz temporária");

    let mock = Rc::new(MockRuntimeHttp::new());
    let candidate = RuntimeCandidate {
        id: "temurin-21.0.3+9".to_string(),
        version: "21.0.3+9".to_string(),
        os: "windows".to_string(),
        arch: "x64".to_string(),
        url: "https://example.test/jdk.zip".to_string(),
        sha256: Some(sha256_hex(&mock.zip_bytes)),
        size: Some(mock.zip_bytes.len() as u64),
        archive: "zip".to_string(),
    };
    let http: Rc<dyn HttpClient> = mock.clone();
    let exe = ensure_runtime(&paths, &http, &candidate, 21).expect("extrai runtime");
    assert!(exe.is_file(), "executável java existe: {}", exe.display());
    assert_eq!(exe.file_name().unwrap().to_string_lossy(), "java.exe");

    let again = ensure_runtime(&paths, &http, &candidate, 21).expect("segunda extração");
    assert_eq!(again, exe);
    assert_eq!(
        mock.downloads.load(Ordering::SeqCst),
        1,
        "segunda chamada não baixa de novo"
    );

    let _ = std::fs::remove_dir_all(paths.root());
}
