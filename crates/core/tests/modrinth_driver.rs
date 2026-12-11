//! Testes de integração do driver Modrinth em Fogo, sem rede real.

use std::rc::Rc;

use fogueira_core::http::{HttpClient, HttpRequest, HttpResponse, default_client};
use fogueira_core::sources::{ContentKind, FogoSource, ModSource, SearchQuery};

struct MockHttp;

impl HttpClient for MockHttp {
    fn request(&self, req: HttpRequest) -> Result<HttpResponse, String> {
        let body = if req.url.contains("/version_file/") {
            r#"{"id":"ver-2","name":"1.2.0","version_number":"1.2.0","game_versions":["1.20.1"],"loaders":["fabric"],"version_type":"release","dependencies":[{"project_id":"dep-1","version_id":null,"dependency_type":"required"}],"files":[{"url":"https://cdn.example/ver-2.jar","filename":"mod-1.2.0.jar","hashes":{"sha1":"abc123","sha512":"def456"},"size":1234,"primary":true}]}"#
        } else if req.url.contains("/version") {
            r#"[{"id":"ver-2","name":"1.2.0","version_number":"1.2.0","game_versions":["1.20.1"],"loaders":["fabric"],"version_type":"release","dependencies":[{"project_id":"dep-1","version_id":null,"dependency_type":"required"}],"files":[{"url":"https://cdn.example/ver-2.jar","filename":"mod-1.2.0.jar","hashes":{"sha1":"abc123","sha512":"def456"},"size":1234,"primary":true}]}]"#
        } else if req.url.contains("/search") {
            r#"{"total_hits":1,"hits":[{"project_id":"abc","slug":"cool-mod","title":"Cool Mod","description":"um mod","icon_url":"https://icon/x.png","downloads":42,"author":"dev","project_type":"mod"}]}"#
        } else if req.url.contains("/project/") {
            r#"{"id":"abc","slug":"cool-mod","title":"Cool Mod","description":"um mod legal","icon_url":"https://icon/x.png","downloads":1000}"#
        } else {
            return Err(format!("URL inesperada: {}", req.url));
        };
        Ok(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: body.to_string(),
        })
    }

    fn download(&self, req: HttpRequest) -> Result<Vec<u8>, String> {
        Ok(format!("conteudo de {}", req.url).into_bytes())
    }
}

fn source() -> FogoSource<'static> {
    let root = std::env::temp_dir().join(format!("fogueira-modrinth-test-{}", std::process::id()));
    let paths = fogueira_core::paths::Paths::with_root(root);
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    let registry = Box::leak(Box::new(
        fogueira_core::drivers::DriverRegistry::load(&paths, Rc::new(MockHttp))
            .expect("carrega registro"),
    ));
    FogoSource::new(registry.by_id("modrinth").expect("driver modrinth"))
}

#[test]
fn meta_is_exposed() {
    let source = source();
    assert_eq!(source.meta().id, "modrinth");
    assert_eq!(source.meta().name, "Modrinth");
    assert!(source.meta().has_capability("search"));
    assert!(source.meta().has_capability("hash_lookup"));
    assert!(source.meta().kinds.contains(&ContentKind::Mod));
}

#[test]
fn search_normalizes_hits() {
    let source = source();
    let results = source
        .search(&SearchQuery {
            text: "cool".to_string(),
            kind: ContentKind::Mod,
            ..Default::default()
        })
        .expect("busca");
    assert_eq!(results.total, 1);
    assert_eq!(results.hits.len(), 1);
    let hit = &results.hits[0];
    assert_eq!(hit.id, "abc");
    assert_eq!(hit.name, "Cool Mod");
    assert_eq!(hit.downloads, 42);
    assert_eq!(hit.kind, Some(ContentKind::Mod));
}

#[test]
fn versions_and_primary_file() {
    let source = source();
    let versions = source
        .versions("abc", Some("1.20.1"), Some("fabric"))
        .expect("versões");
    assert_eq!(versions.len(), 1);
    let version = &versions[0];
    assert_eq!(version.id, "ver-2");
    assert_eq!(version.loaders, vec!["fabric".to_string()]);
    let file = version.primary_file().expect("arquivo primário");
    assert_eq!(file.sha1.as_deref(), Some("abc123"));
    assert_eq!(file.size, 1234);
}

#[test]
fn project_and_hash_lookup() {
    let source = source();
    let project = source.project("abc").expect("projeto");
    assert_eq!(project.id, "abc");
    assert_eq!(project.name, "Cool Mod");
    assert_eq!(project.downloads, Some(1000));

    let found = source
        .hash_lookup("abc123")
        .expect("hash_lookup")
        .expect("versão encontrada");
    assert_eq!(found.id, "ver-2");
    assert_eq!(found.dependencies.len(), 1);
    assert_eq!(found.dependencies[0].kind.as_deref(), Some("required"));
}

#[test]
#[ignore = "rede real: usa a API do Modrinth via curl"]
fn live_search_modrinth() {
    let paths = fogueira_core::paths::Paths::with_root(".");
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    let registry = fogueira_core::drivers::DriverRegistry::load(&paths, default_client())
        .expect("carrega registro");
    let source = FogoSource::new(registry.by_id("modrinth").expect("driver modrinth"));
    let results = source
        .search(&SearchQuery {
            text: "sodium".to_string(),
            kind: ContentKind::Mod,
            game_version: Some("1.20.1".to_string()),
            loader: Some("fabric".to_string()),
            limit: 5,
            ..Default::default()
        })
        .expect("busca real");
    assert!(results.total > 0, "esperava resultados");
    let hit = results.hits.first().expect("ao menos um hit");
    let versions = source
        .versions(&hit.id, Some("1.20.1"), Some("fabric"))
        .expect("versões reais");
    assert!(!versions.is_empty(), "esperava versões");
    assert!(versions[0].primary_file().is_some(), "esperava arquivo");
}
