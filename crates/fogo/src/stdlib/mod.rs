//! Biblioteca padrão exposta aos drivers da linguagem Fogo.
//!
//! Tudo aqui é injetado no escopo global no momento da carga do módulo. A rede
//! passa por um `HttpClient` fornecido pelo Rust, permitindo testes com
//! transporte falso.
//!
//! Organização por responsabilidade: `json` (serialização), `network`
//! (capacidade `network`), `pure` (builtins sem gate), `register`
//! (builtins diretos do registro entre módulos) e este módulo
//! (helpers comuns e sonda `path`).

use std::collections::HashMap;
use std::rc::Rc;

mod json;
mod network;
mod pure;
mod register;

pub use network::install_network;
pub use pure::install_pure;
pub use register::install_register_builtins;
pub use register::{CallRegistry, ModuleApiState};

use json::to_json;

use super::error::FogoError;
use super::interp::{Env, env_define};
use super::value::Value;

pub(crate) fn native<F>(f: F) -> Value
where
    F: Fn(Vec<Value>) -> Result<Value, FogoError> + 'static,
{
    Value::Native(Rc::new(f))
}

use fogueira_base::languages::{Text, tr_default};

pub(crate) fn err(message: impl Into<String>) -> FogoError {
    FogoError::runtime(message, 0, 0)
}

pub(crate) fn arg<'a>(args: &'a [Value], i: usize, ctx: &str) -> Result<&'a Value, FogoError> {
    args.get(i).ok_or_else(|| {
        err(tr_default(
            Text::CoreErrorFogoMissingArgument,
            &[("ctx", ctx.to_string()), ("index", (i + 1).to_string())],
        ))
    })
}

pub(crate) fn as_string(value: &Value, ctx: &str) -> Result<String, FogoError> {
    match value {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(err(tr_default(
            Text::CoreErrorFogoExpectedString,
            &[
                ("ctx", ctx.to_string()),
                ("type", other.type_name().to_string()),
            ],
        ))),
    }
}

fn map_get(map: &Value, key: &str) -> Option<Value> {
    match map {
        Value::Map(m) => m.borrow().get(key).cloned(),
        _ => None,
    }
}

fn map_of<K, I>(entries: I) -> Value
where
    K: Into<String>,
    I: IntoIterator<Item = (K, Value)>,
{
    let mut map = HashMap::new();
    for (key, value) in entries {
        map.insert(key.into(), value);
    }
    Value::map(map)
}

fn tostring(value: &Value) -> String {
    match value {
        Value::Nil => "nil".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => format!("{n}"),
        Value::Str(s) => s.to_string(),
        Value::List(_) | Value::Map(_) => match to_json(value) {
            Ok(json) => serde_json::to_string(&json).unwrap_or_default(),
            Err(_) => String::new(),
        },
        Value::Function(_) | Value::Native(_) => "<function>".to_string(),
    }
}

/// Converte um `Value` em JSON com o mesmo teto de profundidade usado
/// pela stdlib. Exposto para adaptadores de contrato no host.
pub fn value_to_json(value: &Value) -> Result<serde_json::Value, FogoError> {
    json::to_json(value)
}

fn log_line(level: &str, args: &[Value]) -> Result<Value, FogoError> {
    let parts = args.iter().map(tostring).collect::<Vec<_>>();
    let message = format!("[fogo] {level}: {}", parts.join(" "));
    match level {
        "ERROR" => fogueira_base::logging::error(message),
        "WARN" => fogueira_base::logging::warn(message),
        _ => fogueira_base::logging::info(message),
    }
    Ok(Value::Nil)
}

/// Instala o namespace `path` (`path.exists` absoluto, read-only).
/// **Não** vai para todo driver: só quem precisa sondar caminhos fora
/// dos escopos do `fs` — a visão read-only das JVMs dos drivers
/// `runtime` (o detector procura o `java` do sistema) e a super API
/// dos `root`. Ver `ModuleGates` em `fogo/mod.rs`.
pub fn install_path_exists(globals: &Env) {
    let mut path_map = HashMap::new();
    path_map.insert(
        "exists".to_string(),
        native(|args| {
            let p = as_string(arg(&args, 0, "path.exists")?, "path.exists")?;
            Ok(Value::Bool(std::path::Path::new(&p).exists()))
        }),
    );
    env_define(globals, "path", Value::map(path_map));
}

#[cfg(test)]
mod tests;
