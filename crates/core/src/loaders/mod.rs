//! Drivers de loader (capacidade `loader`): versões e plano de instalação
//! descritos por drivers `.f`; o núcleo executa (ver `plan`).

pub mod plan;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::drivers::Driver;
use crate::error::Result;
use crate::fogo::value::Value;
use crate::minecraft::game::platform;
use crate::sources::ContentKind;

#[derive(Debug, Clone)]
pub struct LoaderVersionEntry {
    pub version_id: String,
    pub stable: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoaderLibrary {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoaderFile {
    pub url: String,
    pub path: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoaderProcessor {
    pub main: String,
    #[serde(default)]
    pub classpath: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub sides: Vec<String>,
    #[serde(default)]
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoaderPlan {
    #[serde(default)]
    pub inherits_from: Option<String>,
    #[serde(default)]
    pub main_class: Option<String>,
    /// Major do Java declarado pelo loader (loader tem prioridade sobre
    /// o do download do jogo ao escolher a JVM).
    #[serde(default)]
    pub java_major: Option<u32>,
    #[serde(default)]
    pub version_json: Option<serde_json::Value>,
    #[serde(default)]
    pub libraries: Vec<LoaderLibrary>,
    #[serde(default)]
    pub files: Vec<LoaderFile>,
    #[serde(default)]
    pub processors: Vec<LoaderProcessor>,
    #[serde(default)]
    pub jvm_args: Vec<String>,
    #[serde(default)]
    pub game_args: Vec<String>,
    #[serde(default)]
    pub data: BTreeMap<String, String>,
}

/// Subdiretórios do game dir onde cada tipo de conteúdo deve ser instalado,
/// decidido pelo driver do loader da instância.
#[derive(Debug, Clone)]
pub struct ContentPaths {
    pub mods: String,
    pub resourcepacks: String,
    pub shaderpacks: String,
    pub datapacks: String,
}

impl ContentPaths {
    pub fn for_kind(&self, kind: ContentKind) -> &str {
        match kind {
            ContentKind::Mod | ContentKind::Modpack => &self.mods,
            ContentKind::Resourcepack => &self.resourcepacks,
            ContentKind::Shader => &self.shaderpacks,
            ContentKind::Datapack => &self.datapacks,
        }
    }
}

pub struct FogoLoader<'a> {
    driver: &'a Driver,
}

impl<'a> FogoLoader<'a> {
    pub fn new(driver: &'a Driver) -> Self {
        Self { driver }
    }

    pub fn versions(&self, game_version: &str) -> Result<Vec<LoaderVersionEntry>> {
        let mut ctx = HashMap::new();
        ctx.insert(
            "game_version".to_string(),
            Value::str(game_version.to_string()),
        );
        let value = self.driver.call("loader_versions", Value::map(ctx))?;
        let Value::List(items) = &value else {
            return Err(crate::languages::err_default(
                crate::languages::Text::CoreErrorContractNotList,
                &[("function", "loader_versions".to_string())],
            ));
        };
        let mut out = Vec::new();
        for item in items.borrow().iter() {
            out.push(LoaderVersionEntry {
                version_id: req_string(item, "version_id")?,
                stable: matches!(get(item, "stable"), Some(Value::Bool(true))),
            });
        }
        Ok(out)
    }

    pub fn plan(&self, game_version: &str, loader_version: &str) -> Result<LoaderPlan> {
        let (os, arch) = platform();
        let mut ctx = HashMap::new();
        ctx.insert(
            "game_version".to_string(),
            Value::str(game_version.to_string()),
        );
        ctx.insert(
            "loader_version".to_string(),
            Value::str(loader_version.to_string()),
        );
        ctx.insert("os".to_string(), Value::str(os));
        ctx.insert("arch".to_string(), Value::str(arch));
        ctx.insert("features".to_string(), Value::map(HashMap::new()));
        let value = self.driver.call("loader_plan", Value::map(ctx))?;
        parse_plan(&value)
    }

    /// Pastas de destino de cada tipo de conteúdo nesta instalação,
    /// declaradas pelo driver (`content_paths(ctx)`): quem sabe onde
    /// vai cada coisa é o driver — sem a função ou sem os quatro
    /// campos, é erro (nada de padrão hardcoded no núcleo).
    pub fn content_paths(&self) -> Result<ContentPaths> {
        if !self.driver.has_function("content_paths") {
            return Err(crate::languages::err_default(
                crate::languages::Text::CoreErrorLoaderContentPaths,
                &[("id", self.driver.id.clone())],
            ));
        }
        let value = self
            .driver
            .call("content_paths", Value::map(HashMap::new()))?;
        Ok(ContentPaths {
            mods: content_subdir(&value, "mod", &self.driver.id)?,
            resourcepacks: content_subdir(&value, "resourcepack", &self.driver.id)?,
            shaderpacks: content_subdir(&value, "shader", &self.driver.id)?,
            datapacks: content_subdir(&value, "datapack", &self.driver.id)?,
        })
    }
}

/// Subdiretório de conteúdo vindo do driver: relativo, sem `..`, raiz ou
/// prefixo de disco, e não vazio. Sem isso um loader defeituoso faria o
/// host ler, gravar e excluir fora do game dir da instância.
fn content_subdir(value: &Value, key: &str, driver_id: &str) -> Result<String> {
    let raw = req_string(value, key)?;
    let mut out = std::path::PathBuf::new();
    for component in std::path::Path::new(&raw).components() {
        match component {
            std::path::Component::Normal(part) => out.push(part),
            std::path::Component::CurDir => {}
            _ => {
                return Err(crate::languages::err_default(
                    crate::languages::Text::CoreErrorInvalidPath,
                    &[("path", raw.clone()), ("id", driver_id.to_string())],
                ));
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err(crate::languages::err_default(
            crate::languages::Text::CoreErrorInvalidPath,
            &[("path", raw), ("id", driver_id.to_string())],
        ));
    }
    Ok(out.to_string_lossy().replace('\\', "/"))
}

#[allow(clippy::items_after_test_module)]
#[cfg(test)]
mod tests {
    use super::*;

    fn paths_value(raw: &str) -> Value {
        let mut map = HashMap::new();
        map.insert("mod".to_string(), Value::str(raw.to_string()));
        Value::map(map)
    }

    #[test]
    fn content_subdir_rejects_escape_and_empty() {
        for raw in ["../fora", "a/../../b", "/abs", "", "."] {
            assert!(
                content_subdir(&paths_value(raw), "mod", "loader-x").is_err(),
                "{raw:?} deveria ser rejeitado"
            );
        }
        assert_eq!(
            content_subdir(&paths_value("mods/sub"), "mod", "loader-x").expect("relativo"),
            "mods/sub"
        );
    }
}

fn get(value: &Value, key: &str) -> Option<Value> {
    match value {
        Value::Map(map) => map.borrow().get(key).cloned(),
        _ => None,
    }
}

fn opt_string(value: &Value, key: &str) -> Option<String> {
    match get(value, key) {
        Some(Value::Str(text)) => Some(text.to_string()),
        Some(Value::Number(number)) => Some(number.to_string()),
        _ => None,
    }
}

fn req_string(value: &Value, key: &str) -> Result<String> {
    opt_string(value, key).ok_or_else(|| {
        crate::languages::err_default(
            crate::languages::Text::CoreErrorRequiredField,
            &[("key", key.to_string())],
        )
    })
}

fn opt_u64(value: &Value, key: &str) -> Option<u64> {
    match get(value, key) {
        Some(Value::Number(number)) if number >= 0.0 => Some(number as u64),
        _ => None,
    }
}

fn string_list(value: &Value, key: &str) -> Vec<String> {
    match get(value, key) {
        Some(Value::List(items)) => items
            .borrow()
            .iter()
            .filter_map(|item| match item {
                Value::Str(text) => Some(text.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn value_to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Nil => serde_json::Value::Null,
        Value::Bool(flag) => serde_json::Value::Bool(*flag),
        Value::Number(number) => serde_json::Number::from_f64(*number)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        Value::Str(text) => serde_json::Value::String(text.to_string()),
        Value::List(items) => {
            serde_json::Value::Array(items.borrow().iter().map(value_to_json).collect())
        }
        Value::Map(map) => {
            let mut object = serde_json::Map::new();
            for (key, item) in map.borrow().iter() {
                object.insert(key.clone(), value_to_json(item));
            }
            serde_json::Value::Object(object)
        }
        Value::Function(_) | Value::Native(_) => serde_json::Value::Null,
    }
}

fn parse_plan(value: &Value) -> Result<LoaderPlan> {
    if !matches!(value, Value::Map(_)) {
        return Err(crate::languages::err_default(
            crate::languages::Text::CoreErrorContractNotMap,
            &[("function", "loader_plan".to_string())],
        ));
    }

    let mut libraries = Vec::new();
    if let Some(Value::List(items)) = get(value, "libraries") {
        for item in items.borrow().iter() {
            let Some(url) = opt_string(item, "url") else {
                continue;
            };
            libraries.push(LoaderLibrary {
                name: req_string(item, "name")?,
                url,
                sha1: opt_string(item, "sha1"),
                path: opt_string(item, "path"),
            });
        }
    }

    let mut files = Vec::new();
    if let Some(Value::List(items)) = get(value, "files") {
        for item in items.borrow().iter() {
            files.push(LoaderFile {
                url: req_string(item, "url")?,
                path: req_string(item, "path")?,
                sha1: opt_string(item, "sha1"),
                size: opt_u64(item, "size"),
            });
        }
    }

    let mut processors = Vec::new();
    if let Some(Value::List(items)) = get(value, "processors") {
        for item in items.borrow().iter() {
            processors.push(LoaderProcessor {
                main: req_string(item, "main")?,
                classpath: string_list(item, "classpath"),
                args: string_list(item, "args"),
                sides: string_list(item, "sides"),
                outputs: string_list(item, "outputs"),
            });
        }
    }

    let (mut jvm_args, mut game_args) = (Vec::new(), Vec::new());
    if let Some(args_map) = get(value, "args") {
        jvm_args = string_list(&args_map, "jvm");
        game_args = string_list(&args_map, "game");
    }

    let mut data = BTreeMap::new();
    if let Some(Value::Map(map)) = get(value, "data") {
        for (key, item) in map.borrow().iter() {
            if let Value::Str(text) = item {
                data.insert(key.clone(), text.to_string());
            }
        }
    }

    Ok(LoaderPlan {
        inherits_from: opt_string(value, "inherits_from"),
        main_class: opt_string(value, "main_class"),
        java_major: opt_u64(value, "java_major").map(|n| n as u32),
        version_json: get(value, "version_json").map(|item| value_to_json(&item)),
        libraries,
        files,
        processors,
        jvm_args,
        game_args,
        data,
    })
}
