//! Chamadas de função no interpretador Fogo (`call_value`/`call_function`).
//! Extraído de `interp.rs`: responsabilidade única — invocar valores.

use super::super::error::FogoError;
use super::super::value::{Function, Value};
use super::{Flow, Interpreter, env_define, new_env};
use fogueira_base::languages::{Text, tr_default};

impl Interpreter {
    /// Invoca um valor chamável.
    pub fn call_value(
        &self,
        callee: &Value,
        args: Vec<Value>,
        line: usize,
        col: usize,
    ) -> Result<Value, FogoError> {
        match callee {
            Value::Function(function) => {
                if self.depth.get() >= self.max_depth {
                    return Err(FogoError::limit(
                        tr_default(Text::CoreErrorFogoCallDepth, &[]),
                        line,
                        col,
                    ));
                }
                self.depth.set(self.depth.get() + 1);
                let result = self.call_function(function, args, line, col);
                self.depth.set(self.depth.get() - 1);
                result
            }
            Value::Native(native) => native(args).map_err(|e| e.at(line, col)),
            other => Err(FogoError::runtime(
                tr_default(
                    Text::CoreErrorFogoNotCallable,
                    &[("type", other.type_name().to_string())],
                ),
                line,
                col,
            )),
        }
    }

    fn call_function(
        &self,
        function: &Function,
        args: Vec<Value>,
        line: usize,
        col: usize,
    ) -> Result<Value, FogoError> {
        if function.params.len() != args.len() {
            let name = function
                .name
                .clone()
                .unwrap_or_else(|| tr_default(Text::CoreErrorFogoAnonymousFunction, &[]));
            return Err(FogoError::runtime(
                tr_default(
                    Text::CoreErrorFogoArgumentCount,
                    &[
                        ("name", name),
                        ("expected", function.params.len().to_string()),
                        ("got", args.len().to_string()),
                    ],
                ),
                line,
                col,
            ));
        }
        let scope = new_env(Some(function.env.clone()));
        for (param, arg) in function.params.iter().zip(args) {
            env_define(&scope, param, arg);
        }
        match self.run_block(&scope, &function.body)? {
            Flow::Return(value) => Ok(value),
            Flow::Normal => Ok(Value::Nil),
            Flow::Break => Err(FogoError::runtime(
                tr_default(Text::CoreErrorFogoBreakOutsideLoop, &[]),
                line,
                col,
            )),
        }
    }
}
