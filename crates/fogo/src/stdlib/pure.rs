//! Builtins puros da stdlib Fogo (`install_pure`, sem gate).
//! Extraído de `stdlib.rs`: responsabilidade única — builtins comuns.

use super::super::interp::{Env, env_define};
use super::super::value::Value;
use super::json::{from_json, to_json};
use super::network::percent_encode;
use super::{arg, as_string, err, log_line, map_of, native, tostring};
use fogueira_base::languages::{Text, tr_default};

/// Instala os builtins puros no escopo global (`len`, `push`,
/// `json.*`, `str.*`, …) — de todos, sem gate (os builtins diretos
/// do registro, `function_export`/`function_call`, vêm de
/// `register.rs`, também sempre). Namespaces por capacidade
/// (`http`/`archive`, `fs`, `process`, `path`) são **presence-gated**
/// e instalados pelo host antes do topo do módulo, a partir das
/// capacidades sondadas do `meta()` (ver `ModuleGates` em
/// `fogo/mod.rs` e `drivers.rs`).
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
                let json = serde_json::from_str(&text).map_err(|e| {
                    err(tr_default(
                        Text::CoreErrorFogoJsonParse,
                        &[("error", e.to_string())],
                    ))
                })?;
                Ok(from_json(json))
            }),
        ),
        (
            "encode",
            native(|args| {
                let json = to_json(arg(&args, 0, "json.encode")?)?;
                serde_json::to_string(&json).map(Value::str).map_err(|e| {
                    err(tr_default(
                        Text::CoreErrorFogoJsonEncode,
                        &[("error", e.to_string())],
                    ))
                })
            }),
        ),
        (
            "encode_pretty",
            native(|args| {
                let json = to_json(arg(&args, 0, "json.encode_pretty")?)?;
                serde_json::to_string_pretty(&json)
                    .map(Value::str)
                    .map_err(|e| {
                        err(tr_default(
                            Text::CoreErrorFogoJsonEncodePretty,
                            &[("error", e.to_string())],
                        ))
                    })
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
