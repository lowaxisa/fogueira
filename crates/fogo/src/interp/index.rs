//! Acesso indexado a valores Fogo (`get_index`/`set_index` e afins).
//! Extraído de `interp.rs`: responsabilidade única — indexação/membros.

use super::super::ast::Expr;
use super::super::error::FogoError;
use super::super::value::Value;
use fogueira_base::languages::{Text, tr_default};

pub(super) fn as_number(value: &Value, at: &Expr) -> Result<f64, FogoError> {
    match value {
        Value::Number(n) => Ok(*n),
        other => Err(FogoError::runtime(
            tr_default(
                Text::CoreErrorFogoExpectedNumber,
                &[("type", other.type_name().to_string())],
            ),
            at.line,
            at.col,
        )),
    }
}

pub(super) fn as_index(value: &Value, line: usize, col: usize) -> Result<usize, FogoError> {
    match value {
        Value::Number(n) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => Ok(*n as usize),
        Value::Number(_) => Err(FogoError::runtime(
            tr_default(Text::CoreErrorFogoListIndexInteger, &[]),
            line,
            col,
        )),
        other => Err(FogoError::runtime(
            tr_default(
                Text::CoreErrorFogoListIndexNumber,
                &[("type", other.type_name().to_string())],
            ),
            line,
            col,
        )),
    }
}

pub(super) fn map_key(value: &Value, line: usize, col: usize) -> Result<String, FogoError> {
    match value {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(FogoError::runtime(
            tr_default(
                Text::CoreErrorFogoMapKeyString,
                &[("type", other.type_name().to_string())],
            ),
            line,
            col,
        )),
    }
}

pub(super) fn get_index(
    container: &Value,
    key: &Value,
    line: usize,
    col: usize,
) -> Result<Value, FogoError> {
    match container {
        Value::List(list) => {
            let idx = as_index(key, line, col)?;
            let list = list.borrow();
            list.get(idx).cloned().ok_or_else(|| {
                FogoError::runtime(
                    tr_default(
                        Text::CoreErrorFogoIndexOutOfRange,
                        &[("index", idx.to_string()), ("len", list.len().to_string())],
                    ),
                    line,
                    col,
                )
            })
        }
        Value::Map(map) => {
            let key = map_key(key, line, col)?;
            Ok(map.borrow().get(&key).cloned().unwrap_or(Value::Nil))
        }
        other => Err(FogoError::runtime(
            tr_default(
                Text::CoreErrorFogoCannotIndex,
                &[("type", other.type_name().to_string())],
            ),
            line,
            col,
        )),
    }
}

pub(super) fn set_index(
    container: &Value,
    key: &Value,
    value: Value,
    line: usize,
    col: usize,
) -> Result<(), FogoError> {
    match container {
        Value::List(list) => {
            let idx = as_index(key, line, col)?;
            let mut list = list.borrow_mut();
            let len = list.len();
            if idx >= len {
                return Err(FogoError::runtime(
                    tr_default(
                        Text::CoreErrorFogoIndexOutOfRange,
                        &[("index", idx.to_string()), ("len", len.to_string())],
                    ),
                    line,
                    col,
                ));
            }
            list[idx] = value;
            Ok(())
        }
        Value::Map(map) => {
            let key = map_key(key, line, col)?;
            map.borrow_mut().insert(key, value);
            Ok(())
        }
        other => Err(FogoError::runtime(
            tr_default(
                Text::CoreErrorFogoCannotIndex,
                &[("type", other.type_name().to_string())],
            ),
            line,
            col,
        )),
    }
}
