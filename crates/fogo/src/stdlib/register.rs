//! Registro de funções entre módulos: builtins **diretos**
//! `function_export([...])` / `function_call(registro, função, args)`
//! — sem namespace e sem capacidade: são builtins de todos, como
//! `len`/`push` (instalados sempre, inclusive na sonda do `meta()`).

use std::collections::HashMap;
use std::rc::Rc;

use super::super::FogoModule;
use super::super::error::FogoError;
use super::super::interp::{Env, env_define};
use super::super::value::Value;
use super::{arg, as_string, err, native};
use fogueira_base::languages::{Text, tr_default};

/// Estado por módulo do registro (`function_export` + identidade do
/// chamador p/ `function_call`). Sem gate nenhum: todo módulo tem.
#[derive(Debug, Default)]
pub struct ModuleApiState {
    /// Funções que este módulo exporta ao registro (declaradas via
    /// `function_export([...])` no topo do `.f`).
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

/// Registro compartilhado de funções exportadas por drivers:
/// `(registro, função) -> módulo`. `Weak` para não criar ciclo
/// módulo → registro → módulo.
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

fn builtin_function_export(api: &ModuleApiState, args: Vec<Value>) -> Result<Value, FogoError> {
    let names = arg(&args, 0, "function_export")?.clone();
    let Value::List(list) = names else {
        return Err(err(tr_default(Text::CoreErrorFogoExportNames, &[])));
    };
    let mut allowed = api.allowed_call_functions.borrow_mut();
    for item in list.borrow().iter() {
        let name = as_string(item, "function_export")?;
        if !allowed.contains(&name) {
            allowed.push(name);
        }
    }
    Ok(Value::Nil)
}

fn builtin_function_call(
    calls: &CallRegistry,
    api: &ModuleApiState,
    args: Vec<Value>,
) -> Result<Value, FogoError> {
    let register = as_string(arg(&args, 0, "function_call")?, "function_call")?;
    let function = as_string(arg(&args, 1, "function_call")?, "function_call")?;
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

/// Instala os builtins diretos do registro (`function_export` +
/// `function_call`) no escopo global — de todos, sem capacidade.
pub fn install_register_builtins(globals: &Env, calls: Rc<CallRegistry>, api: Rc<ModuleApiState>) {
    let api_export = api.clone();
    env_define(
        globals,
        "function_export",
        native(move |args| builtin_function_export(&api_export, args)),
    );
    env_define(
        globals,
        "function_call",
        native(move |args| builtin_function_call(&calls, &api, args)),
    );
}
