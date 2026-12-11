//! Driver de runtime (capacidade `runtime`): versões de JVM por provedor.

use std::collections::HashMap;

use crate::drivers::Driver;
use crate::error::Result;
use crate::fogo::value::Value;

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

pub struct FogoRuntime<'a> {
    driver: &'a Driver,
}

impl<'a> FogoRuntime<'a> {
    pub fn new(driver: &'a Driver) -> Self {
        Self { driver }
    }

    pub fn versions(&self, os: &str, arch: &str, major: u32) -> Result<Vec<RuntimeCandidate>> {
        let mut ctx = HashMap::new();
        ctx.insert("os".to_string(), Value::str(os.to_string()));
        ctx.insert("arch".to_string(), Value::str(arch.to_string()));
        ctx.insert("major".to_string(), Value::Number(f64::from(major)));
        let value = self.driver.call("runtime_versions", Value::map(ctx))?;
        parse_candidates(&value)
    }

    /// Flags padrão da JVM deste runtime (opcional no contrato):
    /// `runtime_flags(ctx) -> [string]` com `ctx = {major}`. As flags são
    /// **literais do driver** (heap incluso) — nenhum argumento Java mora
    /// no núcleo; ajustes do usuário vão em `instance.java_args`.
    /// Driver sem a função → nenhuma flag extra.
    pub fn flags(&self, major: u32) -> Result<Vec<String>> {
        if !self.driver.has_function("runtime_flags") {
            return Ok(Vec::new());
        }
        let mut ctx = HashMap::new();
        ctx.insert("major".to_string(), Value::Number(f64::from(major)));
        let value = self.driver.call("runtime_flags", Value::map(ctx))?;
        let Value::List(items) = value else {
            return Err(crate::languages::err_default(
                crate::languages::Text::CoreErrorContractNotList,
                &[("function", "runtime_flags".to_string())],
            ));
        };
        Ok(items
            .borrow()
            .iter()
            .filter_map(|item| match item {
                Value::Str(text) => Some(text.to_string()),
                _ => None,
            })
            .collect())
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

fn parse_candidates(value: &Value) -> Result<Vec<RuntimeCandidate>> {
    let Value::List(items) = value else {
        return Err(crate::languages::err_default(
            crate::languages::Text::CoreErrorContractNotList,
            &[("function", "runtime_versions".to_string())],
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
