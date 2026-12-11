//! Implementação de [`ModSource`] sobre um driver do registro (capacidade `source`).

use std::collections::HashMap;

use crate::drivers::Driver;
use crate::error::Result;
use crate::fogo::value::Value;

use super::{
    ContentKind, ModSource, Project, ProjectVersion, SearchHit, SearchQuery, SearchResults,
    SourceMeta, VersionDependency, VersionFile,
};

/// Fonte: adaptador fino sobre um driver do registro (contrato `source`).
pub struct FogoSource<'a> {
    driver: &'a Driver,
    meta: SourceMeta,
}

impl<'a> FogoSource<'a> {
    pub fn new(driver: &'a Driver) -> Self {
        let meta = SourceMeta {
            id: driver.id.clone(),
            name: driver.name.clone(),
            kinds: driver
                .kinds
                .iter()
                .filter_map(|kind| ContentKind::from_name(kind))
                .collect(),
            capabilities: driver.capabilities.clone(),
        };
        Self { driver, meta }
    }

    fn invoke(&self, function: &str, ctx: Value) -> Result<Value> {
        self.driver.call(function, ctx)
    }
}

impl ModSource for FogoSource<'_> {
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

fn parse_search(value: &Value) -> Result<SearchResults> {
    let total = get(value, "total").as_ref().and_then(num).unwrap_or(0.0) as u64;
    let items = get(value, "items").map(|v| list(&v)).unwrap_or_default();
    let hits = items.iter().map(parse_hit).collect::<Result<Vec<_>>>()?;
    Ok(SearchResults { total, hits })
}

fn parse_hit(value: &Value) -> Result<SearchHit> {
    let id = opt_str(value, "id").ok_or_else(|| {
        crate::languages::err_default(crate::languages::Text::CoreErrorSourceHitNoId, &[])
    })?;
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
    let id = opt_str(value, "id").ok_or_else(|| {
        crate::languages::err_default(crate::languages::Text::CoreErrorSourceProjectNoId, &[])
    })?;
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
        .ok_or_else(|| {
            crate::languages::err_default(crate::languages::Text::CoreErrorSourceVersionNoId, &[])
        })?;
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
        version_number: opt_str(value, "version_number").or_else(|| opt_str(value, "version")),
        date_published: opt_str(value, "date_published"),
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
    let url = opt_str(value, "url").ok_or_else(|| {
        crate::languages::err_default(crate::languages::Text::CoreErrorSourceFileNoUrl, &[])
    })?;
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
