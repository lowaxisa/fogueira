//! Valores em tempo de execução da linguagem Fogo.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use super::ast::Stmt;
use super::error::FogoError;
use super::interp::Env;
use fogueira_base::languages::{Text, tr_default};

/// Assinatura das funções nativas expostas à linguagem.
pub type NativeFunc = dyn Fn(Vec<Value>) -> Result<Value, FogoError>;

/// Função definida em Fogo (closure com ambiente de captura).
pub struct Function {
    pub name: Option<String>,
    pub params: Vec<String>,
    pub body: Rc<Vec<Stmt>>,
    pub env: Env,
}

/// Valor dinâmico da linguagem.
#[derive(Clone)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    Str(Rc<str>),
    List(Rc<RefCell<Vec<Value>>>),
    Map(Rc<RefCell<HashMap<String, Value>>>),
    Function(Rc<Function>),
    Native(Rc<NativeFunc>),
}

impl Value {
    /// Constrói um valor de string.
    pub fn str(s: impl Into<String>) -> Self {
        Value::Str(Rc::from(s.into()))
    }

    /// Constrói um valor de lista.
    pub fn list(items: Vec<Value>) -> Self {
        Value::List(Rc::new(RefCell::new(items)))
    }

    /// Constrói um valor de mapa.
    pub fn map(entries: HashMap<String, Value>) -> Self {
        Value::Map(Rc::new(RefCell::new(entries)))
    }

    /// Regra de veracidade: apenas `nil` e `false` são falsos.
    pub fn is_truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    /// Nome do tipo, para `type()` e mensagens de erro.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::Str(_) => "string",
            Value::List(_) => "list",
            Value::Map(_) => "map",
            Value::Function(_) | Value::Native(_) => "function",
        }
    }

    /// Igualdade estrutural para escalares; identidade para referências.
    pub fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
            (Value::Map(a), Value::Map(b)) => Rc::ptr_eq(a, b),
            (Value::Function(a), Value::Function(b)) => Rc::ptr_eq(a, b),
            (Value::Native(a), Value::Native(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Representação textual usada por `..` (apenas escalares).
    pub fn to_display(&self) -> Result<String, FogoError> {
        match self {
            Value::Nil => Ok("nil".to_string()),
            Value::Bool(b) => Ok(b.to_string()),
            Value::Number(n) => Ok(format!("{n}")),
            Value::Str(s) => Ok(s.to_string()),
            Value::List(_) | Value::Map(_) => Err(FogoError::runtime(
                tr_default(Text::CoreErrorFogoConcatListMap, &[]),
                0,
                0,
            )),
            Value::Function(_) | Value::Native(_) => Err(FogoError::runtime(
                tr_default(Text::CoreErrorFogoConcatFunction, &[]),
                0,
                0,
            )),
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => write!(f, "nil"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Number(n) => write!(f, "{n}"),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::List(l) => f.debug_list().entries(l.borrow().iter()).finish(),
            Value::Map(m) => f.debug_map().entries(m.borrow().iter()).finish(),
            Value::Function(_) => write!(f, "<function>"),
            Value::Native(_) => write!(f, "<native>"),
        }
    }
}
