//! Biblioteca padrão exposta aos drivers da linguagem Fogo.
//!
//! Tudo aqui é injetado no escopo global no momento da carga do módulo. A rede
//! passa por um [`HttpClient`] fornecido pelo Rust, permitindo testes com
//! transporte falso.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::FogoModule;
use super::error::FogoError;
use super::interp::{Env, env_define};
use super::value::Value;
use crate::http::{HttpClient, HttpRequest, HttpResponse};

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

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn append_query(url: &mut String, query: &Value) -> Result<(), FogoError> {
    let Value::Map(pairs) = query else {
        return Err(err(tr_default(Text::CoreErrorFogoQueryNotMap, &[])));
    };
    let mut rendered = Vec::new();
    for (key, value) in pairs.borrow().iter() {
        let text = match value {
            Value::Str(s) => s.to_string(),
            Value::Number(n) => format!("{n}"),
            Value::Bool(b) => b.to_string(),
            Value::Nil => continue,
            other => {
                return Err(err(tr_default(
                    Text::CoreErrorFogoQueryValue,
                    &[("type", other.type_name().to_string())],
                )));
            }
        };
        rendered.push(format!("{}={}", percent_encode(key), percent_encode(&text)));
    }
    if !rendered.is_empty() {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&rendered.join("&"));
    }
    Ok(())
}

fn headers_from(value: Option<Value>) -> Result<Vec<(String, String)>, FogoError> {
    let mut headers = Vec::new();
    if let Some(Value::Map(map)) = value {
        for (key, value) in map.borrow().iter() {
            let text = match value {
                Value::Str(s) => s.to_string(),
                Value::Number(n) => format!("{n}"),
                Value::Bool(b) => b.to_string(),
                other => {
                    return Err(err(tr_default(
                        Text::CoreErrorFogoHeaderInvalid,
                        &[
                            ("key", key.clone()),
                            ("type", other.type_name().to_string()),
                        ],
                    )));
                }
            };
            headers.push((key.clone(), text));
        }
    }
    Ok(headers)
}

fn response_value(resp: HttpResponse) -> Value {
    let headers = resp
        .headers
        .into_iter()
        .map(|(k, v)| (k, Value::str(v)))
        .collect::<Vec<_>>();
    let headers = map_of(headers);
    map_of(vec![
        ("status", Value::Number(resp.status as f64)),
        ("headers", headers),
        ("body", Value::str(resp.body)),
    ])
}

fn http_request(client: &Rc<dyn HttpClient>, args: Vec<Value>) -> Result<Value, FogoError> {
    let opts = arg(&args, 0, "http.request")?;
    let url =
        map_get(opts, "url").ok_or_else(|| err(tr_default(Text::CoreErrorFogoUrlRequired, &[])))?;
    let mut url = as_string(&url, "http.request")?;
    let method = match map_get(opts, "method") {
        Some(value) => as_string(&value, "http.request")?,
        None => "GET".to_string(),
    };
    if let Some(query) = map_get(opts, "query") {
        append_query(&mut url, &query)?;
    }
    let headers = headers_from(map_get(opts, "headers"))?;
    let body = match map_get(opts, "body") {
        Some(Value::Nil) | None => None,
        Some(Value::Str(s)) => Some(s.to_string()),
        Some(other) => {
            return Err(err(tr_default(
                Text::CoreErrorFogoBodyNotString,
                &[("type", other.type_name().to_string())],
            )));
        }
    };
    let response = client
        .request(HttpRequest {
            method,
            url,
            headers,
            body,
        })
        .map_err(err)?;
    Ok(response_value(response))
}

fn http_get(client: &Rc<dyn HttpClient>, args: Vec<Value>) -> Result<Value, FogoError> {
    let url = as_string(arg(&args, 0, "http.get")?, "http.get")?;
    let headers = headers_from(args.get(1).cloned())?;
    let response = client
        .request(HttpRequest {
            method: "GET".to_string(),
            url,
            headers,
            body: None,
        })
        .map_err(err)?;
    Ok(response_value(response))
}

fn to_json(value: &Value) -> Result<serde_json::Value, FogoError> {
    use serde_json::Value as Json;
    Ok(match value {
        Value::Nil => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Number(n) => serde_json::Number::from_f64(*n)
            .map(Json::Number)
            .unwrap_or(Json::Null),
        Value::Str(s) => Json::String(s.to_string()),
        Value::List(list) => Json::Array(
            list.borrow()
                .iter()
                .map(to_json)
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Value::Map(map) => {
            let mut object = serde_json::Map::new();
            for (key, value) in map.borrow().iter() {
                object.insert(key.clone(), to_json(value)?);
            }
            Json::Object(object)
        }
        Value::Function(_) | Value::Native(_) => {
            return Err(err(tr_default(Text::CoreErrorFogoSerializeFunction, &[])));
        }
    })
}

fn from_json(json: serde_json::Value) -> Value {
    use serde_json::Value as Json;
    match json {
        Json::Null => Value::Nil,
        Json::Bool(b) => Value::Bool(b),
        Json::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
        Json::String(s) => Value::str(s),
        Json::Array(items) => Value::list(items.into_iter().map(from_json).collect()),
        Json::Object(object) => {
            let mut map = HashMap::new();
            for (key, value) in object {
                map.insert(key, from_json(value));
            }
            Value::map(map)
        }
    }
}

/// Memo de uma entrada só de `archive.json_at`: a URL da última
/// descarga + os bytes, p/ chamadas consecutivas à mesma URL
/// (ex.: o pareamento forge/neoforge) baixarem uma vez por carga.
type ArchiveMemo = Rc<RefCell<Option<(String, Rc<Vec<u8>>)>>>;

fn archive_json_at(
    client: &Rc<dyn HttpClient>,
    memo: &ArchiveMemo,
    args: Vec<Value>,
) -> Result<Value, FogoError> {
    use std::io::Read as _;

    let url = as_string(arg(&args, 0, "archive.json_at")?, "archive.json_at")?;
    let entry_name = as_string(arg(&args, 1, "archive.json_at")?, "archive.json_at")?;
    let bytes: Rc<Vec<u8>> = {
        let hit = memo
            .borrow()
            .as_ref()
            .and_then(|(cached_url, bytes)| (cached_url == &url).then(|| bytes.clone()));
        match hit {
            Some(bytes) => bytes,
            None => {
                let req = HttpRequest {
                    method: "GET".to_string(),
                    url: url.clone(),
                    headers: Vec::new(),
                    body: None,
                };
                let downloaded = client.download(req).map_err(|e| {
                    err(tr_default(
                        Text::CoreErrorFogoArchiveDownload,
                        &[("url", url.clone()), ("error", e.to_string())],
                    ))
                })?;
                let rc = Rc::new(downloaded);
                *memo.borrow_mut() = Some((url.clone(), rc.clone()));
                rc
            }
        }
    };
    let cursor = std::io::Cursor::new(bytes.as_slice());
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoArchiveInvalidZip,
            &[("url", url.clone()), ("error", e.to_string())],
        ))
    })?;
    let mut entry = archive.by_name(&entry_name).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoArchiveEntry,
            &[("entry", entry_name.clone()), ("error", e.to_string())],
        ))
    })?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoArchiveRead,
            &[("entry", entry_name.clone()), ("error", e.to_string())],
        ))
    })?;
    let json = serde_json::from_str(&text).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoArchiveInvalidJson,
            &[("error", e.to_string())],
        ))
    })?;
    Ok(from_json(json))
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

/// Instala os builtins puros no escopo global (`len`, `push`,
/// `json.*`, `str.*`, …) — de todos, sem gate. Namespaces por
/// capacidade (`register`, `http`/`archive`, `fs`, `process`, `path`)
/// são **presence-gated** e instalados pelo host antes do topo do
/// módulo, a partir das capacidades sondadas do `meta()` (ver
/// `ModuleGates` em `fogo/mod.rs` e `drivers.rs`).
pub fn install_pure(globals: &Env) {
    env_define(
        globals,
        "len",
        native(|args| {
            let value = arg(&args, 0, "len")?;
            let n = match value {
                Value::Str(s) => s.chars().count() as f64,
                Value::List(list) => list.borrow().len() as f64,
                Value::Map(map) => map.borrow().len() as f64,
                other => {
                    return Err(err(tr_default(
                        Text::CoreErrorFogoLenUnsupported,
                        &[("type", other.type_name().to_string())],
                    )));
                }
            };
            Ok(Value::Number(n))
        }),
    );
    env_define(
        globals,
        "type",
        native(|args| Ok(Value::str(arg(&args, 0, "type")?.type_name()))),
    );
    env_define(
        globals,
        "tostring",
        native(|args| Ok(Value::str(tostring(arg(&args, 0, "tostring")?)))),
    );
    env_define(
        globals,
        "tonumber",
        native(|args| {
            let value = arg(&args, 0, "tonumber")?;
            let number = match value {
                Value::Number(n) => Some(*n),
                Value::Str(s) => s.trim().parse::<f64>().ok(),
                _ => None,
            };
            Ok(number.map(Value::Number).unwrap_or(Value::Nil))
        }),
    );
    env_define(
        globals,
        "push",
        native(|args| {
            let value = arg(&args, 0, "push")?.clone();
            let Value::List(list) = value else {
                return Err(err(tr_default(Text::CoreErrorFogoPushNotList, &[])));
            };
            list.borrow_mut().push(arg(&args, 1, "push")?.clone());
            Ok(Value::Nil)
        }),
    );
    env_define(
        globals,
        "keys",
        native(|args| {
            let value = arg(&args, 0, "keys")?.clone();
            let Value::Map(map) = value else {
                return Err(err(tr_default(Text::CoreErrorFogoKeysNotMap, &[])));
            };
            let keys = map
                .borrow()
                .keys()
                .map(|key| Value::str(key.clone()))
                .collect();
            Ok(Value::list(keys))
        }),
    );
    env_define(
        globals,
        "range",
        native(|args| {
            let n = match arg(&args, 0, "range")? {
                Value::Number(n) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => *n as usize,
                _ => {
                    return Err(err(tr_default(Text::CoreErrorFogoRangeInteger, &[])));
                }
            };
            // Teto de alocação: nativas não consomem "passos" do avaliador.
            if n > 1_000_000 {
                return Err(err(tr_default(Text::CoreErrorFogoRangeTooLarge, &[])));
            }
            Ok(Value::list(
                (0..n).map(|i| Value::Number(i as f64)).collect(),
            ))
        }),
    );
    env_define(
        globals,
        "error",
        native(|args| Err(err(tostring(arg(&args, 0, "error")?)))),
    );
    env_define(
        globals,
        "assert",
        native(|args| {
            if arg(&args, 0, "assert")?.is_truthy() {
                Ok(Value::Nil)
            } else {
                let message = match args.get(1) {
                    Some(value) => tostring(value),
                    None => tr_default(Text::CoreErrorFogoAssertFailed, &[]),
                };
                Err(err(message))
            }
        }),
    );

    let json = map_of(vec![
        (
            "parse",
            native(|args| {
                let text = as_string(arg(&args, 0, "json.parse")?, "json.parse")?;
                let json =
                    serde_json::from_str(&text).map_err(|e| err(format!("json.parse: {e}")))?;
                Ok(from_json(json))
            }),
        ),
        (
            "encode",
            native(|args| {
                let json = to_json(arg(&args, 0, "json.encode")?)?;
                serde_json::to_string(&json)
                    .map(Value::str)
                    .map_err(|e| err(format!("json.encode: {e}")))
            }),
        ),
        (
            "encode_pretty",
            native(|args| {
                let json = to_json(arg(&args, 0, "json.encode_pretty")?)?;
                serde_json::to_string_pretty(&json)
                    .map(Value::str)
                    .map_err(|e| err(format!("json.encode_pretty: {e}")))
            }),
        ),
    ]);
    env_define(globals, "json", json);

    let env_ns = map_of(vec![(
        "get",
        native(|args| {
            let name = as_string(arg(&args, 0, "env.get")?, "env.get")?;
            if !name.starts_with("FOGUEIRA_") {
                return Ok(Value::Nil);
            }
            Ok(std::env::var(&name).map(Value::str).unwrap_or(Value::Nil))
        }),
    )]);
    env_define(globals, "env", env_ns);

    let str_ns = map_of(vec![
        (
            "split",
            native(|args| {
                let text = as_string(arg(&args, 0, "str.split")?, "str.split")?;
                let sep = as_string(arg(&args, 1, "str.split")?, "str.split")?;
                let parts = if sep.is_empty() {
                    text.chars().map(|c| Value::str(c.to_string())).collect()
                } else {
                    text.split(&sep).map(Value::str).collect()
                };
                Ok(Value::list(parts))
            }),
        ),
        (
            "join",
            native(|args| {
                let value = arg(&args, 0, "str.join")?.clone();
                let Value::List(list) = value else {
                    return Err(err(tr_default(Text::CoreErrorFogoJoinNotList, &[])));
                };
                let sep = as_string(arg(&args, 1, "str.join")?, "str.join")?;
                let parts = list
                    .borrow()
                    .iter()
                    .map(tostring)
                    .collect::<Vec<_>>()
                    .join(&sep);
                Ok(Value::str(parts))
            }),
        ),
        (
            "lower",
            native(|args| {
                Ok(Value::str(
                    as_string(arg(&args, 0, "str.lower")?, "str.lower")?.to_lowercase(),
                ))
            }),
        ),
        (
            "upper",
            native(|args| {
                Ok(Value::str(
                    as_string(arg(&args, 0, "str.upper")?, "str.upper")?.to_uppercase(),
                ))
            }),
        ),
        (
            "trim",
            native(|args| {
                Ok(Value::str(
                    as_string(arg(&args, 0, "str.trim")?, "str.trim")?.trim(),
                ))
            }),
        ),
        (
            "replace",
            native(|args| {
                let text = as_string(arg(&args, 0, "str.replace")?, "str.replace")?;
                let from = as_string(arg(&args, 1, "str.replace")?, "str.replace")?;
                let to = as_string(arg(&args, 2, "str.replace")?, "str.replace")?;
                Ok(Value::str(text.replace(&from, &to)))
            }),
        ),
        (
            "contains",
            native(|args| {
                let text = as_string(arg(&args, 0, "str.contains")?, "str.contains")?;
                let needle = as_string(arg(&args, 1, "str.contains")?, "str.contains")?;
                Ok(Value::Bool(text.contains(&needle)))
            }),
        ),
        (
            "starts_with",
            native(|args| {
                let text = as_string(arg(&args, 0, "str.starts_with")?, "str.starts_with")?;
                let prefix = as_string(arg(&args, 1, "str.starts_with")?, "str.starts_with")?;
                Ok(Value::Bool(text.starts_with(&prefix)))
            }),
        ),
    ]);
    env_define(globals, "str", str_ns);

    let url_ns = map_of(vec![(
        "encode",
        native(|args| {
            Ok(Value::str(percent_encode(&as_string(
                arg(&args, 0, "url.encode")?,
                "url.encode",
            )?)))
        }),
    )]);
    env_define(globals, "url", url_ns);

    let log_ns = map_of(vec![
        ("info", native(|args| log_line("info", &args))),
        ("warn", native(|args| log_line("warn", &args))),
        ("error", native(|args| log_line("error", &args))),
    ]);
    env_define(globals, "log", log_ns);
}

/// Instala os namespaces da capacidade `network` (`http` +
/// `archive`) — antes do topo, só p/ quem a declara (capacidade
/// sondada do `meta()`). Mescla no mapa `http` existente (um
/// `root`+`network` já pode ter `download` da super API — não pode
/// ser apagado).
pub fn install_network(globals: &Env, http: Rc<dyn HttpClient>) {
    if super::interp::env_get(globals, "http").is_none() {
        env_define(globals, "http", Value::map(HashMap::new()));
    }
    let Some(Value::Map(map)) = super::interp::env_get(globals, "http") else {
        return;
    };
    let mut map = map.borrow_mut();
    let client_request = http.clone();
    map.insert(
        "request".to_string(),
        native(move |args| http_request(&client_request, args)),
    );
    let client_get = http.clone();
    map.insert(
        "get".to_string(),
        native(move |args| http_get(&client_get, args)),
    );
    drop(map);

    let mut archive_map = HashMap::new();
    let archive_memo: ArchiveMemo = Rc::new(RefCell::new(None));
    archive_map.insert(
        "json_at".to_string(),
        native(move |args| archive_json_at(&http, &archive_memo, args)),
    );
    env_define(globals, "archive", Value::map(archive_map));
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
