//! Implementação de [`ModSource`] sobre um módulo Fogo carregado.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::{FogueiraError, Result};
use crate::fogo::FogoModule;
use crate::fogo::value::Value;
use crate::http::HttpClient;

use super::{
    CURSEFORGE_DRIVER, ContentKind, MODRINTH_DRIVER, ModSource, Project, ProjectVersion, SearchHit,
    SearchQuery, SearchResults, SourceMeta, VersionDependency, VersionFile,
};

/// Fonte cujo comportamento vem de um driver Fogo.
pub struct FogoSource {
    module: RefCell<FogoModule>,
    meta: SourceMeta,
}

impl FogoSource {
    /// Carrega um driver a partir do código-fonte.
    pub fn load(id: &str, source: &str, http: Rc<dyn HttpClient>) -> Result<Self> {
        let mut module = FogoModule::from_source(source, http)
            .map_err(|e| FogueiraError::msg(format!("driver '{id}': {e}")))?;
        let value = module
            .call("meta", Vec::new())
            .map_err(|e| FogueiraError::msg(format!("driver '{id}': meta(): {e}")))?;
        let meta = parse_meta(id, &value)?;
        Ok(Self {
            module: RefCell::new(module),
            meta,
        })
    }

    /// Carrega o driver Modrinth embutido.
    pub fn modrinth(http: Rc<dyn HttpClient>) -> Result<Self> {
        Self::load("modrinth", MODRINTH_DRIVER, http)
    }

    /// Carrega o driver CurseForge embutido.
    pub fn curseforge(http: Rc<dyn HttpClient>) -> Result<Self> {
        Self::load("curseforge", CURSEFORGE_DRIVER, http)
    }

    fn invoke(&self, function: &str, ctx: Value) -> Result<Value> {
        let result = self.module.borrow_mut().call(function, vec![ctx]);
        result.map_err(|e| FogueiraError::msg(format!("fonte '{}' {function}: {e}", self.meta.id)))
    }
}

impl ModSource for FogoSource {
    fn meta(&self) -> &SourceMeta {
        &self.meta
    }

    fn search(&self, query: &SearchQuery) -> Result<SearchResults> {
        let value = self.invoke("search", search_ctx(query))?;
        parse_search(&value)
    }

    fn project(&self, id: &str) -> Result<Project> {
        let mut ctx = HashMap::new();
        ctx.insert("project_id".to_string(), Value::str(id));
        let value = self.invoke("project", Value::map(ctx))?;
        parse_project(&value)
    }

    fn versions(
        &self,
        id: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
    ) -> Result<Vec<ProjectVersion>> {
        let mut ctx = HashMap::new();
        ctx.insert("project_id".to_string(), Value::str(id));
        if let Some(gv) = game_version {
            ctx.insert("game_version".to_string(), Value::str(gv));
        }
        if let Some(loader) = loader {
            ctx.insert("loader".to_string(), Value::str(loader));
        }
        let value = self.invoke("versions", Value::map(ctx))?;
        let items = list(&value);
        items.iter().map(parse_version).collect()
    }

    fn hash_lookup(&self, sha1: &str) -> Result<Option<ProjectVersion>> {
        let mut ctx = HashMap::new();
        ctx.insert("sha1".to_string(), Value::str(sha1));
        let value = self.invoke("hash_lookup", Value::map(ctx))?;
        if matches!(value, Value::Nil) {
            Ok(None)
        } else {
            Ok(Some(parse_version(&value)?))
        }
    }
}

fn search_ctx(query: &SearchQuery) -> Value {
    let mut ctx = HashMap::new();
    ctx.insert("query".to_string(), Value::str(query.text.clone()));
    ctx.insert("kind".to_string(), Value::str(query.kind.as_str()));
    ctx.insert("limit".to_string(), Value::Number(query.limit as f64));
    ctx.insert("offset".to_string(), Value::Number(query.offset as f64));
    if let Some(gv) = &query.game_version {
        ctx.insert("game_version".to_string(), Value::str(gv.clone()));
    }
    if let Some(loader) = &query.loader {
        ctx.insert("loader".to_string(), Value::str(loader.clone()));
    }
    if let Some(sort) = &query.sort {
        ctx.insert("sort".to_string(), Value::str(sort.clone()));
    }
    Value::map(ctx)
}

fn get(map: &Value, key: &str) -> Option<Value> {
    match map {
        Value::Map(m) => m.borrow().get(key).cloned(),
        _ => None,
    }
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::Str(s) => Some(s.to_string()),
        _ => None,
    }
}

fn opt_str(map: &Value, key: &str) -> Option<String> {
    get(map, key).as_ref().and_then(text)
}

fn num(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => Some(*n),
        _ => None,
    }
}

fn uint(value: &Value) -> u64 {
    match value {
        Value::Number(n) if *n > 0.0 => *n as u64,
        _ => 0,
    }
}

fn list(value: &Value) -> Vec<Value> {
    match value {
        Value::List(items) => items.borrow().clone(),
        _ => Vec::new(),
    }
}

fn string_list(value: &Value) -> Vec<String> {
    list(value).iter().filter_map(text).collect()
}

fn parse_meta(fallback_id: &str, value: &Value) -> Result<SourceMeta> {
    let id = opt_str(value, "id").unwrap_or_else(|| fallback_id.to_string());
    let name = opt_str(value, "name").unwrap_or_else(|| id.clone());
    let api = get(value, "api").as_ref().and_then(num).unwrap_or(1.0) as u32;
    let kinds = get(value, "kinds")
        .map(|v| string_list(&v))
        .unwrap_or_default()
        .iter()
        .filter_map(|name| ContentKind::from_name(name))
        .collect();
    let capabilities = get(value, "capabilities")
        .map(|v| string_list(&v))
        .unwrap_or_default();
    Ok(SourceMeta {
        api,
        id,
        name,
        kinds,
        capabilities,
    })
}

fn parse_search(value: &Value) -> Result<SearchResults> {
    let total = get(value, "total").as_ref().and_then(num).unwrap_or(0.0) as u64;
    let items = get(value, "items").map(|v| list(&v)).unwrap_or_default();
    let hits = items.iter().map(parse_hit).collect::<Result<Vec<_>>>()?;
    Ok(SearchResults { total, hits })
}

fn parse_hit(value: &Value) -> Result<SearchHit> {
    let id =
        opt_str(value, "id").ok_or_else(|| FogueiraError::msg("fonte: item de busca sem 'id'"))?;
    Ok(SearchHit {
        id,
        name: opt_str(value, "name").unwrap_or_default(),
        description: opt_str(value, "description").unwrap_or_default(),
        author: opt_str(value, "author"),
        icon: opt_str(value, "icon"),
        downloads: get(value, "downloads").as_ref().map(uint).unwrap_or(0),
        kind: opt_str(value, "kind").and_then(|name| ContentKind::from_name(&name)),
    })
}

fn parse_project(value: &Value) -> Result<Project> {
    let id = opt_str(value, "id").ok_or_else(|| FogueiraError::msg("fonte: projeto sem 'id'"))?;
    let versions = match get(value, "versions") {
        Some(v) => list(&v)
            .iter()
            .map(parse_version)
            .collect::<Result<Vec<_>>>()?,
        None => Vec::new(),
    };
    Ok(Project {
        id,
        name: opt_str(value, "name").unwrap_or_default(),
        description: opt_str(value, "description").unwrap_or_default(),
        author: opt_str(value, "author"),
        icon: opt_str(value, "icon"),
        downloads: get(value, "downloads").as_ref().map(uint),
        kind: opt_str(value, "kind").and_then(|name| ContentKind::from_name(&name)),
        versions,
    })
}

fn parse_version(value: &Value) -> Result<ProjectVersion> {
    let id = opt_str(value, "version_id")
        .or_else(|| opt_str(value, "id"))
        .ok_or_else(|| FogueiraError::msg("fonte: versão sem 'id'"))?;
    let files = get(value, "files")
        .map(|v| list(&v))
        .unwrap_or_default()
        .iter()
        .map(parse_file)
        .collect::<Result<Vec<_>>>()?;
    let dependencies = get(value, "dependencies")
        .map(|v| list(&v))
        .unwrap_or_default()
        .iter()
        .map(parse_dependency)
        .collect();
    Ok(ProjectVersion {
        id,
        name: opt_str(value, "name").unwrap_or_default(),
        game_versions: get(value, "game_versions")
            .map(|v| string_list(&v))
            .unwrap_or_default(),
        loaders: get(value, "loaders")
            .map(|v| string_list(&v))
            .unwrap_or_default(),
        release_type: opt_str(value, "release_type"),
        dependencies,
        files,
    })
}

fn parse_file(value: &Value) -> Result<VersionFile> {
    let url = opt_str(value, "url")
        .ok_or_else(|| FogueiraError::msg("fonte: arquivo de versão sem 'url'"))?;
    let primary = matches!(get(value, "primary"), Some(Value::Bool(true)));
    Ok(VersionFile {
        url,
        filename: opt_str(value, "filename").unwrap_or_default(),
        sha1: opt_str(value, "sha1")
            .or_else(|| get(value, "hashes").and_then(|h| opt_str(&h, "sha1"))),
        sha512: opt_str(value, "sha512")
            .or_else(|| get(value, "hashes").and_then(|h| opt_str(&h, "sha512"))),
        size: get(value, "size").as_ref().map(uint).unwrap_or(0),
        primary,
    })
}

fn parse_dependency(value: &Value) -> VersionDependency {
    VersionDependency {
        project_id: opt_str(value, "project_id"),
        version_id: opt_str(value, "version_id"),
        kind: opt_str(value, "kind"),
    }
}
