//! Árvore sintática abstrata (AST) da linguagem Fogo.

/// Operador unário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// `not`
    Not,
    /// `-`
    Neg,
}

/// Operador binário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    /// `..` — concatenação.
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// Operador lógico curto-circuitante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOp {
    And,
    Or,
}

/// Expressão com posição de origem.
#[derive(Debug, Clone)]
pub struct Expr {
    /// Conteúdo da expressão.
    pub kind: ExprKind,
    /// Linha (base 1).
    pub line: usize,
    /// Coluna (base 1).
    pub col: usize,
}

/// Conteúdo de uma expressão.
#[derive(Debug, Clone)]
pub enum ExprKind {
    Nil,
    Bool(bool),
    Number(f64),
    Str(String),
    Var(String),
    List(Vec<Expr>),
    Map(Vec<(String, Expr)>),
    Function {
        params: Vec<String>,
        body: Vec<Stmt>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Logical {
        op: LogicalOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
}

/// Comando (statement).
#[derive(Debug, Clone)]
pub enum Stmt {
    /// `local nome = expr`
    Local {
        name: String,
        value: Expr,
    },
    /// `alvo = expr` (alvo é variável ou índice)
    Assign {
        target: Expr,
        value: Expr,
    },
    /// `function nome(...) ... end`
    FunctionDecl {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
    },
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_body: Option<Vec<Stmt>>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    For {
        names: Vec<String>,
        iter: Expr,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    Break,
    Expr(Expr),
}
