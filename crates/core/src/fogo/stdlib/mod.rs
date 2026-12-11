//! Biblioteca padrão exposta aos drivers da linguagem Fogo.
//!
//! Tudo aqui é injetado no escopo global no momento da carga do módulo. A rede
//! passa por um `HttpClient` fornecido pelo Rust, permitindo testes com
//! transporte falso.
//!
//! Organização por responsabilidade: `json` (serialização), `network`
//! (capacidade `network`), `pure` (builtins sem gate) e este módulo
//! (helpers comuns, registro `register` e sonda `path`).

use std::collections::HashMap;
use std::rc::Rc;

mod json;
mod network;
mod pure;

pub use network::install_network;
pub use pure::install_pure;

use json::to_json;

use super::FogoModule;
use super::error::FogoError;
use super::interp::{Env, env_define};
use super::value::Value;

pub(crate) fn native<F>(f: F) -> Value
where
    F: Fn(Vec<Value>) -> Result<Value, FogoError> + 'static,
{
    Value::Native(Rc::new(f))
}

/// Estado por módulo da API `register` (`function_export` +
/// identidade do chamador p/ `function_call`). Os gates de
/// capacidade são por **presença** de namespace (instalação pós-meta
/// em `drivers.rs`), não por flag aqui.
#[derive(Debug, Default)]
pub struct ModuleApiState {
    /// Funções que este módulo exporta ao registro (declaradas via
    /// `register.function_export([...])` no topo do `.f`; só
    /// honradas se o driver declarar a capacidade `register` no meta).
    pub allowed_call_functions: std::cell::RefCell<Vec<String>>,
    /// Caminho do arquivo `.f` deste módulo (arg `call_filepath`).
    pub caller_path: std::cell::RefCell<String>,
    /// Registro (`meta.id`) deste módulo (arg `call_fileregister`).
    pub caller_register: std::cell::RefCell<String>,
}

impl ModuleApiState {
    pub fn new(caller_path: impl Into<String>) -> Self {
        Self {
            allowed_call_functions: std::cell::RefCell::new(Vec::new()),
            caller_path: std::cell::RefCell::new(caller_path.into()),
            caller_register: std::cell::RefCell::new(String::new()),
        }
    }
}

/// Registro compartilhado de funções exportadas por drivers com a
/// capacidade `register`: `(registro, função) -> módulo`. `Weak` para
/// não criar ciclo módulo → registro → módulo.
#[derive(Debug, Default)]
pub struct CallRegistry {
    pub entries: std::cell::RefCell<HashMap<(String, String), std::rc::Weak<FogoModule>>>,
}

impl CallRegistry {
    pub fn register(&self, register: &str, function: &str, module: &Rc<FogoModule>) {
        self.entries.borrow_mut().insert(
            (register.to_string(), function.to_string()),
            Rc::downgrade(module),
        );
    }
}

fn register_function_export(api: &ModuleApiState, args: Vec<Value>) -> Result<Value, FogoError> {
    let names = arg(&args, 0, "register.function_export")?.clone();
    let Value::List(list) = names else {
        return Err(err(tr_default(Text::CoreErrorFogoExportNames, &[])));
    };
    let mut allowed = api.allowed_call_functions.borrow_mut();
    for item in list.borrow().iter() {
        let name = as_string(item, "register.function_export")?;
        if !allowed.contains(&name) {
            allowed.push(name);
        }
    }
    Ok(Value::Nil)
}

fn register_function_call(
    calls: &CallRegistry,
    api: &ModuleApiState,
    args: Vec<Value>,
) -> Result<Value, FogoError> {
    // Presença-gated: esta função só é instalada no namespace
    // `register` quando o meta sondado declara a capacidade
    // `register` (ver `install_register`); sem ela, nem existe.
    let register = as_string(
        arg(&args, 0, "register.function_call")?,
        "register.function_call",
    )?;
    let function = as_string(
        arg(&args, 1, "register.function_call")?,
        "register.function_call",
    )?;
    let mut full_args = vec![
        Value::str(api.caller_path.borrow().clone()),
        Value::str(api.caller_register.borrow().clone()),
    ];
    match args.get(2) {
        Some(Value::List(list)) => full_args.extend(list.borrow().iter().cloned()),
        Some(Value::Nil) | None => {}
        Some(_) => {
            return Err(err(tr_default(Text::CoreErrorFogoCallArgs, &[])));
        }
    }
    let target = calls
        .entries
        .borrow()
        .get(&(register.clone(), function.clone()))
        .and_then(|weak| weak.upgrade())
        .ok_or_else(|| {
            err(tr_default(
                Text::CoreErrorFogoNotRegistered,
                &[
                    ("register", register.clone()),
                    ("function", function.clone()),
                ],
            ))
        })?;
    target.call_nested(&function, full_args).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoCallFailed,
            &[
                ("register", register.clone()),
                ("function", function.clone()),
                ("error", e.to_string()),
            ],
        ))
    })
}

use crate::languages::{Text, tr_default};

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

fn log_line(level: &str, args: &[Value]) -> Result<Value, FogoError> {
    let parts = args.iter().map(tostring).collect::<Vec<_>>();
    eprintln!("[fogo] {level}: {}", parts.join(" "));
    Ok(Value::Nil)
}

/// Instala o namespace `register` completo (`function_export` +
/// `function_call`) — só com a capacidade `register`, decidido pelo
/// host a partir do `meta()` sondado, **antes** de executar o topo
/// do módulo: sem a capacidade, o namespace nem existe.
pub fn install_register(globals: &Env, calls: Rc<CallRegistry>, api: Rc<ModuleApiState>) {
    let mut map = HashMap::new();
    let api_export = api.clone();
    map.insert(
        "function_export".to_string(),
        native(move |args| register_function_export(&api_export, args)),
    );
    let calls_call = calls.clone();
    map.insert(
        "function_call".to_string(),
        native(move |args| register_function_call(&calls_call, &api, args)),
    );
    env_define(globals, "register", Value::map(map));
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
