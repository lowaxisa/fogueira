//! Interpretador tree-walking da linguagem Fogo.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::ast::{BinOp, Expr, ExprKind, LogicalOp, Stmt, UnaryOp};
use super::error::FogoError;
use super::value::{Function, Value};

/// Ambiente lexical (escopo) com encadeamento para o escopo pai.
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

/// Atribui a uma variável existente; se não existir, cria no escopo global.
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
    let mut root = env.clone();
    loop {
        let parent = root.borrow().parent.clone();
        match parent {
            Some(p) => root = p,
            None => break,
        }
    }
    root.borrow_mut().vars.insert(name.to_string(), value);
}

/// Resultado do fluxo de controle de um bloco.
enum Flow {
    Normal,
    Return(Value),
    Break,
}

/// Interpretador com limites de passos e de profundidade de chamadas.
pub struct Interpreter {
    steps: u64,
    max_steps: u64,
    depth: usize,
    max_depth: usize,
}

impl Interpreter {
    /// Cria um interpretador com limites padrão.
    pub fn new() -> Self {
        Self {
            steps: 0,
            max_steps: 5_000_000,
            depth: 0,
            max_depth: 200,
        }
    }

    /// Reinicia os contadores antes de uma chamada de topo.
    pub fn begin_call(&mut self) {
        self.steps = 0;
        self.depth = 0;
    }

    /// Executa um conjunto de comandos no escopo global (inicialização).
    pub fn run_module(&mut self, stmts: &[Stmt], globals: &Env) -> Result<(), FogoError> {
        self.begin_call();
        self.run_block(globals, stmts)?;
        Ok(())
    }

    /// Executa comandos soltos e devolve o valor da última expressão.
    pub fn run_script(&mut self, env: &Env, stmts: &[Stmt]) -> Result<Value, FogoError> {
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

    fn tick(&mut self, line: usize, col: usize) -> Result<(), FogoError> {
        self.steps += 1;
        if self.steps > self.max_steps {
            return Err(FogoError::runtime(
                "limite de passos excedido (possível laço infinito)",
                line,
                col,
            ));
        }
        Ok(())
    }

    fn run_block(&mut self, env: &Env, stmts: &[Stmt]) -> Result<Flow, FogoError> {
        for stmt in stmts {
            match self.exec(env, stmt)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec(&mut self, env: &Env, stmt: &Stmt) -> Result<Flow, FogoError> {
        match stmt {
            Stmt::Local { name, value } => {
                let value = self.eval(env, value)?;
                env_define(env, name, value);
                Ok(Flow::Normal)
            }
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
                            "alvo de atribuição inválido",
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
                            format!("'for' espera list ou map, recebeu {}", other.type_name()),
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
            Stmt::Expr(expr) => {
                self.eval(env, expr)?;
                Ok(Flow::Normal)
            }
        }
    }

    fn eval(&mut self, env: &Env, expr: &Expr) -> Result<Value, FogoError> {
        self.tick(expr.line, expr.col)?;
        match &expr.kind {
            ExprKind::Nil => Ok(Value::Nil),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Number(n) => Ok(Value::Number(*n)),
            ExprKind::Str(s) => Ok(Value::str(s.clone())),
            ExprKind::Var(name) => env_get(env, name).ok_or_else(|| {
                FogoError::runtime(
                    format!("variável '{name}' não definida"),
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
                            format!("'-' espera number, recebeu {}", other.type_name()),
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
        &mut self,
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
                            return Err(FogoError::runtime("divisão por zero", at.line, at.col));
                        }
                        a / b
                    }
                    BinOp::Mod => {
                        if b == 0.0 {
                            return Err(FogoError::runtime("módulo por zero", at.line, at.col));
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
        &mut self,
        callee: &Value,
        args: Vec<Value>,
        line: usize,
        col: usize,
    ) -> Result<Value, FogoError> {
        match callee {
            Value::Function(function) => {
                if self.depth >= self.max_depth {
                    return Err(FogoError::runtime(
                        "profundidade de chamadas excedida",
                        line,
                        col,
                    ));
                }
                self.depth += 1;
                let result = self.call_function(function, args, line, col);
                self.depth -= 1;
                result
            }
            Value::Native(native) => native(args).map_err(|e| e.at(line, col)),
            other => Err(FogoError::runtime(
                format!("'{}' não é chamável", other.type_name()),
                line,
                col,
            )),
        }
    }

    fn call_function(
        &mut self,
        function: &Function,
        args: Vec<Value>,
        line: usize,
        col: usize,
    ) -> Result<Value, FogoError> {
        if function.params.len() != args.len() {
            let name = function.name.as_deref().unwrap_or("<anônima>");
            return Err(FogoError::runtime(
                format!(
                    "função '{name}' espera {} argumento(s), recebeu {}",
                    function.params.len(),
                    args.len()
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
                "'break' usado fora de um laço",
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
            format!("esperado number, recebeu {}", other.type_name()),
            at.line,
            at.col,
        )),
    }
}

fn as_index(value: &Value, line: usize, col: usize) -> Result<usize, FogoError> {
    match value {
        Value::Number(n) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => Ok(*n as usize),
        Value::Number(_) => Err(FogoError::runtime(
            "índice de lista deve ser inteiro não-negativo",
            line,
            col,
        )),
        other => Err(FogoError::runtime(
            format!(
                "índice de lista deve ser number, recebeu {}",
                other.type_name()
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
            format!(
                "chave de mapa deve ser string, recebeu {}",
                other.type_name()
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
                    format!("índice {idx} fora dos limites (len={})", list.len()),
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
            format!("não é possível indexar {}", other.type_name()),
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
                    format!("índice {idx} fora dos limites (len={len})"),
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
            format!("não é possível indexar {}", other.type_name()),
            line,
            col,
        )),
    }
}
