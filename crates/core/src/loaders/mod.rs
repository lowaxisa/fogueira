//! Drivers de loader (capacidade `loader`): versões e plano de instalação
//! descritos por drivers `.f`; o núcleo executa (ver `plan`).

pub mod plan;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::drivers::Driver;
use crate::error::{FogueiraError, Result};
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

impl Default for ContentPaths {
    fn default() -> Self {
        Self {
            mods: "mods".to_string(),
            resourcepacks: "resourcepacks".to_string(),
            shaderpacks: "shaderpacks".to_string(),
            datapacks: "datapacks".to_string(),
        }
    }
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
            return Err(FogueiraError::msg(
                "loader_versions deve retornar uma lista",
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

    /// Id com que este loader aparece nas dependências dos metadados de mods
    /// (função opcional `loader_dep_id` do driver). `None` = não declara.
    pub fn loader_dep_id(&self) -> Option<String> {
        let value = self
            .driver
            .call("loader_dep_id", Value::map(HashMap::new()))
            .ok()?;
        match value {
            Value::Str(text) => Some(text.to_string()),
            _ => None,
        }
    }

    /// Pastas de destino de cada tipo de conteúdo nesta instalação
    /// (padrões vanilla quando o driver não define `content_paths`).
    pub fn content_paths(&self) -> ContentPaths {
        let mut paths = ContentPaths::default();
        let Ok(value) = self
            .driver
            .call("content_paths", Value::map(HashMap::new()))
        else {
            return paths;
        };
        if let Some(value) = opt_string(&value, "mod") {
            paths.mods = value;
        }
        if let Some(value) = opt_string(&value, "resourcepack") {
            paths.resourcepacks = value;
        }
        if let Some(value) = opt_string(&value, "shader") {
            paths.shaderpacks = value;
        }
        if let Some(value) = opt_string(&value, "datapack") {
            paths.datapacks = value;
        }
        paths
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
        return Err(FogueiraError::msg("loader_plan deve retornar um mapa"));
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
        version_json: get(value, "version_json").map(|item| value_to_json(&item)),
        libraries,
        files,
        processors,
        jvm_args,
        game_args,
        data,
    })
}
