//! Driver de runtime (capacidade `runtime`): versões de JVM por provedor.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::{FogueiraError, Result};
use crate::fogo::FogoModule;
use crate::fogo::value::Value;
use crate::http::HttpClient;

pub const TEMURIN_DRIVER: &str = include_str!("../../assets/runtimes/temurin.f");

#[derive(Debug, Clone)]
pub struct RuntimeCandidate {
    pub id: String,
    pub version: String,
    pub os: String,
    pub arch: String,
    pub url: String,
    pub sha256: Option<String>,
    pub size: Option<u64>,
    pub archive: String,
}

pub struct FogoRuntime {
    module: RefCell<FogoModule>,
    id: String,
}

impl FogoRuntime {
    pub fn load(id: &str, source: &str, http: Rc<dyn HttpClient>) -> Result<Self> {
        let mut module = FogoModule::from_source(source, http)
            .map_err(|e| FogueiraError::msg(format!("runtime '{id}': {e}")))?;
        module
            .call("meta", Vec::new())
            .map_err(|e| FogueiraError::msg(format!("runtime '{id}': meta(): {e}")))?;
        Ok(Self {
            module: RefCell::new(module),
            id: id.to_string(),
        })
    }

    pub fn temurin(http: Rc<dyn HttpClient>) -> Result<Self> {
        Self::load("temurin", TEMURIN_DRIVER, http)
    }

    pub fn versions(&self, os: &str, arch: &str, major: u32) -> Result<Vec<RuntimeCandidate>> {
        let mut ctx = HashMap::new();
        ctx.insert("os".to_string(), Value::str(os.to_string()));
        ctx.insert("arch".to_string(), Value::str(arch.to_string()));
        ctx.insert("major".to_string(), Value::Number(f64::from(major)));
        let value = self
            .module
            .borrow_mut()
            .call("runtime_versions", vec![Value::map(ctx)])
            .map_err(|e| FogueiraError::msg(format!("runtime '{}': {e}", self.id)))?;
        parse_candidates(&value)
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
    opt_string(value, key)
        .ok_or_else(|| FogueiraError::msg(format!("campo obrigatório ausente: {key}")))
}

fn opt_u64(value: &Value, key: &str) -> Option<u64> {
    match get(value, key) {
        Some(Value::Number(number)) if number >= 0.0 => Some(number as u64),
        _ => None,
    }
}

fn parse_candidates(value: &Value) -> Result<Vec<RuntimeCandidate>> {
    let Value::List(items) = value else {
        return Err(FogueiraError::msg(
            "runtime_versions deve retornar uma lista",
        ));
    };
    let items = items.borrow().clone();
    let mut out = Vec::new();
    for item in &items {
        out.push(RuntimeCandidate {
            id: req_string(item, "id")?,
            version: opt_string(item, "version").unwrap_or_default(),
            os: opt_string(item, "os").unwrap_or_default(),
            arch: opt_string(item, "arch").unwrap_or_default(),
            url: req_string(item, "url")?,
            sha256: opt_string(item, "sha256"),
            size: opt_u64(item, "size"),
            archive: opt_string(item, "archive").unwrap_or_else(|| "zip".to_string()),
        });
    }
    Ok(out)
}
