//! Interpretador tree-walking da linguagem Fogo.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use super::ast::{BinOp, Expr, ExprKind, LogicalOp, Stmt, UnaryOp};
use super::error::FogoError;
use super::value::{Function, Value};

/// Ambiente lexical (escopo) com encadeamento para o escopo pai.
use crate::languages::{Text, tr_default};

pub type Env = Rc<RefCell<EnvData>>;

/// Dados de um escopo.
pub struct EnvData {
    pub vars: HashMap<String, Value>,
    pub parent: Option<Env>,
}

/// Cria um novo escopo, opcionalmente filho de outro.
pub fn new_env(parent: Option<Env>) -> Env {
    Rc::new(RefCell::new(EnvData {
        vars: HashMap::new(),
        parent,
    }))
}

/// Busca uma variável subindo a cadeia de escopos.
pub fn env_get(env: &Env, name: &str) -> Option<Value> {
    let mut cur = Some(env.clone());
    while let Some(scope) = cur {
        let next = {
            let borrowed = scope.borrow();
            if let Some(value) = borrowed.vars.get(name) {
                return Some(value.clone());
            }
            borrowed.parent.clone()
        };
        cur = next;
    }
    None
}

/// Define uma variável no escopo atual.
pub fn env_define(env: &Env, name: &str, value: Value) {
    env.borrow_mut().vars.insert(name.to_string(), value);
}

/// Atribui a uma variável existente (no escopo mais próximo que a tiver);
/// se não existir, cria no escopo atual.
fn env_assign(env: &Env, name: &str, value: Value) {
    let mut cur = Some(env.clone());
    while let Some(scope) = cur {
        let (has, next) = {
            let borrowed = scope.borrow();
            (borrowed.vars.contains_key(name), borrowed.parent.clone())
        };
        if has {
            scope.borrow_mut().vars.insert(name.to_string(), value);
            return;
        }
        cur = next;
    }
    env.borrow_mut().vars.insert(name.to_string(), value);
}

/// Resultado do fluxo de controle de um bloco.
enum Flow {
    Normal,
    Return(Value),
    Break,
}

/// Interpretador com limites de passos e de profundidade de chamadas.
/// Estado (steps/depth) em `Cell`: chamadas aninhadas entre módulos
/// (ex.: `register.function_call`, inclusive de um módulo para si mesmo)
/// compartilham o mesmo interpretador sem conflito de borrow.
pub struct Interpreter {
    steps: Cell<u64>,
    max_steps: u64,
    depth: Cell<usize>,
    max_depth: usize,
}

impl Interpreter {
    /// Cria um interpretador com limites padrão.
    pub fn new() -> Self {
        Self {
            steps: Cell::new(0),
            max_steps: 5_000_000,
            depth: Cell::new(0),
            max_depth: 200,
        }
    }

    /// Reinicia os contadores antes de uma chamada de topo.
    pub fn begin_call(&self) {
        self.steps.set(0);
        self.depth.set(0);
    }

    /// Executa um conjunto de comandos no escopo global (inicialização).
    pub fn run_module(&self, stmts: &[Stmt], globals: &Env) -> Result<(), FogoError> {
        self.begin_call();
        self.run_block(globals, stmts)?;
        Ok(())
    }

    /// Executa comandos soltos e devolve o valor da última expressão.
    pub fn run_script(&self, env: &Env, stmts: &[Stmt]) -> Result<Value, FogoError> {
        let mut last = Value::Nil;
        for stmt in stmts {
            if let Stmt::Expr(expr) = stmt {
                last = self.eval(env, expr)?;
            } else if let Flow::Return(value) = self.exec(env, stmt)? {
                return Ok(value);
            }
        }
        Ok(last)
    }

    fn tick(&self, line: usize, col: usize) -> Result<(), FogoError> {
        let steps = self.steps.get() + 1;
        self.steps.set(steps);
        if steps > self.max_steps {
            return Err(FogoError::runtime(
                tr_default(Text::CoreErrorFogoStepLimit, &[]),
                line,
                col,
            ));
        }
        Ok(())
    }

    fn run_block(&self, env: &Env, stmts: &[Stmt]) -> Result<Flow, FogoError> {
        for stmt in stmts {
            match self.exec(env, stmt)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec(&self, env: &Env, stmt: &Stmt) -> Result<Flow, FogoError> {
        match stmt {
            Stmt::Assign { target, value } => {
                let value = self.eval(env, value)?;
                match &target.kind {
                    ExprKind::Var(name) => env_assign(env, name, value),
                    ExprKind::Index { object, index } => {
                        let container = self.eval(env, object)?;
                        let key = self.eval(env, index)?;
                        set_index(&container, &key, value, target.line, target.col)?;
                    }
                    _ => {
                        return Err(FogoError::runtime(
                            tr_default(Text::CoreErrorFogoInvalidAssignTarget, &[]),
                            target.line,
                            target.col,
                        ));
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::FunctionDecl { name, params, body } => {
                let function = Function {
                    name: Some(name.clone()),
                    params: params.clone(),
                    body: Rc::new(body.clone()),
                    env: env.clone(),
                };
                env_define(env, name, Value::Function(Rc::new(function)));
                Ok(Flow::Normal)
            }
            Stmt::If {
                branches,
                else_body,
            } => {
                for (cond, body) in branches {
                    if self.eval(env, cond)?.is_truthy() {
                        let scope = new_env(Some(env.clone()));
                        return self.run_block(&scope, body);
                    }
                }
                if let Some(body) = else_body {
                    let scope = new_env(Some(env.clone()));
                    return self.run_block(&scope, body);
                }
                Ok(Flow::Normal)
            }
            Stmt::While { cond, body } => {
                loop {
                    if !self.eval(env, cond)?.is_truthy() {
                        break;
                    }
                    self.tick(cond.line, cond.col)?;
                    let scope = new_env(Some(env.clone()));
                    match self.run_block(&scope, body)? {
                        Flow::Normal => {}
                        Flow::Break => break,
                        ret @ Flow::Return(_) => return Ok(ret),
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::For { names, iter, body } => {
                let iterable = self.eval(env, iter)?;
                let items = match &iterable {
                    Value::List(list) => list
                        .borrow()
                        .iter()
                        .enumerate()
                        .map(|(i, v)| (Value::Number(i as f64), v.clone()))
                        .collect::<Vec<_>>(),
                    Value::Map(map) => map
                        .borrow()
                        .iter()
                        .map(|(k, v)| (Value::str(k.clone()), v.clone()))
                        .collect::<Vec<_>>(),
                    other => {
                        return Err(FogoError::runtime(
                            tr_default(
                                Text::CoreErrorFogoForNotIterable,
                                &[("type", other.type_name().to_string())],
                            ),
                            iter.line,
                            iter.col,
                        ));
                    }
                };
                for (key, value) in items {
                    self.tick(iter.line, iter.col)?;
                    let scope = new_env(Some(env.clone()));
                    if names.len() == 1 {
                        env_define(&scope, &names[0], value);
                    } else {
                        env_define(&scope, &names[0], key);
                        env_define(&scope, &names[1], value);
                    }
                    match self.run_block(&scope, body)? {
                        Flow::Normal => {}
                        Flow::Break => break,
                        ret @ Flow::Return(_) => return Ok(ret),
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::Return(expr) => {
                let value = match expr {
                    Some(expr) => self.eval(env, expr)?,
                    None => Value::Nil,
                };
                Ok(Flow::Return(value))
            }
            Stmt::Break => Ok(Flow::Break),
            Stmt::Try {
                body,
                error_name,
                handler,
            } => {
                let scope = new_env(Some(env.clone()));
                // Erro de limite (steps/depth) zera os contadores p/ o
                // tratador não estourar no primeiro tick.
                let saved_steps = self.steps.get();
                let saved_depth = self.depth.get();
                match self.run_block(&scope, body) {
                    Ok(flow) => Ok(flow),
                    Err(err) => {
                        self.steps.set(saved_steps);
                        self.depth.set(saved_depth);
                        let handler_scope = new_env(Some(scope.clone()));
                        if let Some(name) = error_name {
                            env_define(&handler_scope, name, Value::str(err.to_string()));
                        }
                        self.run_block(&handler_scope, handler)
                    }
                }
            }
            Stmt::Expr(expr) => {
                self.eval(env, expr)?;
                Ok(Flow::Normal)
            }
        }
    }

    fn eval(&self, env: &Env, expr: &Expr) -> Result<Value, FogoError> {
        self.tick(expr.line, expr.col)?;
        match &expr.kind {
            ExprKind::Nil => Ok(Value::Nil),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Number(n) => Ok(Value::Number(*n)),
            ExprKind::Str(s) => Ok(Value::str(s.clone())),
            ExprKind::Var(name) => env_get(env, name).ok_or_else(|| {
                FogoError::runtime(
                    tr_default(
                        Text::CoreErrorFogoUndefinedVariable,
                        &[("name", name.to_string())],
                    ),
                    expr.line,
                    expr.col,
                )
            }),
            ExprKind::List(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.eval(env, item)?);
                }
                Ok(Value::list(values))
            }
            ExprKind::Map(entries) => {
                let mut map = HashMap::with_capacity(entries.len());
                for (key, value) in entries {
                    map.insert(key.clone(), self.eval(env, value)?);
                }
                Ok(Value::map(map))
            }
            ExprKind::Function { params, body } => {
                let function = Function {
                    name: None,
                    params: params.clone(),
                    body: Rc::new(body.clone()),
                    env: env.clone(),
                };
                Ok(Value::Function(Rc::new(function)))
            }
            ExprKind::Unary { op, expr: inner } => {
                let value = self.eval(env, inner)?;
                match op {
                    UnaryOp::Not => Ok(Value::Bool(!value.is_truthy())),
                    UnaryOp::Neg => match value {
                        Value::Number(n) => Ok(Value::Number(-n)),
                        other => Err(FogoError::runtime(
                            tr_default(
                                Text::CoreErrorFogoNegateNumber,
                                &[("type", other.type_name().to_string())],
                            ),
                            expr.line,
                            expr.col,
                        )),
                    },
                }
            }
            ExprKind::Binary { op, left, right } => self.eval_binary(*op, left, right, env, expr),
            ExprKind::Logical { op, left, right } => {
                let left = self.eval(env, left)?;
                match op {
                    LogicalOp::And => {
                        if left.is_truthy() {
                            self.eval(env, right)
                        } else {
                            Ok(left)
                        }
                    }
                    LogicalOp::Or => {
                        if left.is_truthy() {
                            Ok(left)
                        } else {
                            self.eval(env, right)
                        }
                    }
                }
            }
            ExprKind::Index { object, index } => {
                let container = self.eval(env, object)?;
                let key = self.eval(env, index)?;
                get_index(&container, &key, expr.line, expr.col)
            }
            ExprKind::Call { callee, args } => {
                let callee = self.eval(env, callee)?;
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.eval(env, arg)?);
                }
                self.call_value(&callee, values, expr.line, expr.col)
            }
        }
    }

    fn eval_binary(
        &self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        env: &Env,
        at: &Expr,
    ) -> Result<Value, FogoError> {
        let l = self.eval(env, left)?;
        let r = self.eval(env, right)?;
        match op {
            BinOp::Concat => {
                let s = format!("{}{}", l.to_display()?, r.to_display()?);
                Ok(Value::str(s))
            }
            BinOp::Eq => Ok(Value::Bool(l.equals(&r))),
            BinOp::Ne => Ok(Value::Bool(!l.equals(&r))),
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                let a = as_number(&l, at)?;
                let b = as_number(&r, at)?;
                let value = match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => {
                        if b == 0.0 {
                            return Err(FogoError::runtime(
                                tr_default(Text::CoreErrorFogoDivisionByZero, &[]),
                                at.line,
                                at.col,
                            ));
                        }
                        a / b
                    }
                    BinOp::Mod => {
                        if b == 0.0 {
                            return Err(FogoError::runtime(
                                tr_default(Text::CoreErrorFogoModuloByZero, &[]),
                                at.line,
                                at.col,
                            ));
                        }
                        a % b
                    }
                    _ => unreachable!(),
                };
                Ok(Value::Number(value))
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let a = as_number(&l, at)?;
                let b = as_number(&r, at)?;
                let value = match op {
                    BinOp::Lt => a < b,
                    BinOp::Le => a <= b,
                    BinOp::Gt => a > b,
                    BinOp::Ge => a >= b,
                    _ => unreachable!(),
                };
                Ok(Value::Bool(value))
            }
        }
    }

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
                    return Err(FogoError::runtime(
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

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
}

fn as_number(value: &Value, at: &Expr) -> Result<f64, FogoError> {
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

fn as_index(value: &Value, line: usize, col: usize) -> Result<usize, FogoError> {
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

fn map_key(value: &Value, line: usize, col: usize) -> Result<String, FogoError> {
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

fn get_index(container: &Value, key: &Value, line: usize, col: usize) -> Result<Value, FogoError> {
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

fn set_index(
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
