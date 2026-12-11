//! Conversão `Value` Fogo <-> `serde_json` (com teto de profundidade).
//! Extraído de `stdlib.rs`: responsabilidade única — serialização JSON.

use std::collections::HashMap;

use super::super::value::Value;
use super::err;
use crate::error::FogoError;
use fogueira_base::languages::{Text, tr_default};

/// Teto de profundidade da serialização JSON de um valor Fogo.
/// Coerente com o teto de aninhamento do parser (`MAX_PARSE_DEPTH`
/// em `parser.rs`): dado construído em
/// Fogo pode ser aninhado em runtime (ex.: `a = []; push(a, a)`)
/// criando ciclo — sem guarda, `to_json` recursivo estouraria a pilha.
/// 256 é folgado p/ dados legítimos (JSON de plans/manifesto raramente
/// passa de dezenas de níveis) e mantém pilha/drop bem abaixo do teto.
pub(super) const MAX_JSON_DEPTH: usize = 256;

pub(super) fn to_json(value: &Value) -> Result<serde_json::Value, FogoError> {
    to_json_at(value, 0)
}

pub(super) fn to_json_at(value: &Value, depth: usize) -> Result<serde_json::Value, FogoError> {
    use serde_json::Value as Json;
    if depth > MAX_JSON_DEPTH {
        return Err(err(tr_default(
            Text::CoreErrorFogoJsonTooDeep,
            &[("limit", MAX_JSON_DEPTH.to_string())],
        )));
    }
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
                .map(|item| to_json_at(item, depth + 1))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Value::Map(map) => {
            let mut object = serde_json::Map::new();
            for (key, value) in map.borrow().iter() {
                object.insert(key.clone(), to_json_at(value, depth + 1)?);
            }
            Json::Object(object)
        }
        Value::Function(_) | Value::Native(_) => {
            return Err(err(tr_default(Text::CoreErrorFogoSerializeFunction, &[])));
        }
    })
}

pub(super) fn from_json(json: serde_json::Value) -> Value {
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
