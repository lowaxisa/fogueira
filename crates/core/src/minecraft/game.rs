//! Driver de jogo (capacidade `game`): o driver sabe como instalar; aqui só
//! executamos o plano normalizado que ele devolve.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::drivers::Driver;
use crate::error::Result;
use crate::fogo::value::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlanFile {
    #[serde(default)]
    pub path: Option<String>,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlanLibrary {
    pub name: String,
    #[serde(default)]
    pub artifact: Option<PlanFile>,
    #[serde(default)]
    pub classifiers: BTreeMap<String, PlanFile>,
    #[serde(default)]
    pub natives: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlanAssetIndex {
    pub id: String,
    #[serde(default)]
    pub url: Option<String>,
    /// SHA-1 do JSON do índice (verificado no download/cache).
    #[serde(default)]
    pub sha1: Option<String>,
    /// Modelo de URL dos objetos (`{prefix}` = 2 primeiros hex do hash,
    /// `{hash}` = hash completo), descrito pelo driver do jogo.
    #[serde(default)]
    pub objects_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GamePlan {
    pub version_id: String,
    #[serde(default)]
    pub main_class: Option<String>,
    #[serde(default)]
    pub java_major: Option<u32>,
    #[serde(default)]
    pub jvm_args: Vec<String>,
    #[serde(default)]
    pub game_args: Vec<String>,
    #[serde(default)]
    pub client: Option<PlanFile>,
    #[serde(default)]
    pub libraries: Vec<PlanLibrary>,
    #[serde(default)]
    pub asset_index: Option<PlanAssetIndex>,
    /// Hash do fonte do driver que gerou o plano (invalidação do cache
    /// em disco quando o `.f` muda). Genérico: o core não interpreta.
    #[serde(default)]
    pub driver_hash: String,
    /// JSON cru da versão (formato público do manifesto) devolvido pelo
    /// driver quando disponível. O host usa só para herdar args de launch
    /// de loaders; não é fonte de identidade nem de download.
    #[serde(default)]
    pub version_json: Option<serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct GameVersion {
    pub id: String,
    pub kind: String,
    pub url: String,
    pub sha1: Option<String>,
}

/// Sistema operacional/arquitetura nos nomes usados pela origem
/// (`windows`/`osx`/`linux` e `x86_64`/`x86`/`arm64`).
pub fn platform() -> (String, String) {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
    .to_string();
    let arch = if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "x86") {
        "x86"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        std::env::consts::ARCH
    }
    .to_string();
    (os, arch)
}

pub struct FogoGame<'a> {
    driver: &'a Driver,
}

impl<'a> FogoGame<'a> {
    pub fn new(driver: &'a Driver) -> Self {
        Self { driver }
    }

    pub fn versions(&self) -> Result<Vec<GameVersion>> {
        let value = self
            .driver
            .call("game_versions", Value::map(HashMap::new()))?;
        let Value::List(items) = &value else {
            return Err(crate::languages::err_default(
                crate::languages::Text::CoreErrorContractNotList,
                &[("function", "game_versions".to_string())],
            ));
        };
        let mut out = Vec::new();
        for item in items.borrow().iter() {
            out.push(GameVersion {
                id: req_string(item, "id")?,
                kind: opt_string(item, "type").unwrap_or_default(),
                url: req_string(item, "url")?,
                sha1: opt_string(item, "sha1"),
            });
        }
        Ok(out)
    }

    pub fn plan(&self, version_id: &str) -> Result<GamePlan> {
        let (os, arch) = platform();
        let mut ctx = HashMap::new();
        ctx.insert("version_id".to_string(), Value::str(version_id.to_string()));
        ctx.insert("os".to_string(), Value::str(os));
        ctx.insert("arch".to_string(), Value::str(arch));
        ctx.insert("features".to_string(), Value::map(HashMap::new()));
        let value = self.driver.call("game_plan", Value::map(ctx))?;
        parse_plan(&value)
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

fn opt_u32(value: &Value, key: &str) -> Option<u32> {
    opt_u64(value, key).map(|number| number as u32)
}

fn parse_file(value: &Value) -> Option<PlanFile> {
    if !matches!(value, Value::Map(_)) {
        return None;
    }
    let url = opt_string(value, "url")?;
    Some(PlanFile {
        path: opt_string(value, "path"),
        url,
        sha1: opt_string(value, "sha1"),
        size: opt_u64(value, "size"),
    })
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

fn parse_plan(value: &Value) -> Result<GamePlan> {
    if !matches!(value, Value::Map(_)) {
        return Err(crate::languages::err_default(
            crate::languages::Text::CoreErrorContractNotMap,
            &[("function", "game_plan".to_string())],
        ));
    }
    let mut libraries = Vec::new();
    if let Some(Value::List(items)) = get(value, "libraries") {
        for item in items.borrow().iter() {
            let mut classifiers = BTreeMap::new();
            if let Some(Value::Map(map)) = get(item, "classifiers") {
                for (name, file) in map.borrow().iter() {
                    if let Some(file) = parse_file(file) {
                        classifiers.insert(name.clone(), file);
                    }
                }
            }
            let mut natives = BTreeMap::new();
            if let Some(Value::Map(map)) = get(item, "natives") {
                for (os, template) in map.borrow().iter() {
                    if let Value::Str(text) = template {
                        natives.insert(os.clone(), text.to_string());
                    }
                }
            }
            libraries.push(PlanLibrary {
                name: req_string(item, "name")?,
                artifact: get(item, "artifact").and_then(|artifact| parse_file(&artifact)),
                classifiers,
                natives,
            });
        }
    }

    let asset_index = get(value, "asset_index").and_then(|index| {
        if matches!(index, Value::Map(_)) {
            Some(PlanAssetIndex {
                id: opt_string(&index, "id").unwrap_or_default(),
                url: opt_string(&index, "url"),
                sha1: opt_string(&index, "sha1"),
                objects_url: opt_string(&index, "objects_url"),
            })
        } else {
            None
        }
    });

    Ok(GamePlan {
        version_id: req_string(value, "version_id")?,
        main_class: opt_string(value, "main_class"),
        java_major: opt_u32(value, "java_major"),
        jvm_args: string_list(value, "jvm_args"),
        game_args: string_list(value, "game_args"),
        client: get(value, "client").and_then(|client| parse_file(&client)),
        libraries,
        asset_index,
        driver_hash: opt_string(value, "driver_hash").unwrap_or_default(),
        version_json: get(value, "version_json")
            .and_then(|raw| crate::fogo::stdlib::value_to_json(&raw).ok()),
    })
}
