//! Limites anti-aninhamento da AST (guards do parser Fogo).
//! Extraído de `parser.rs`: responsabilidade única — tetos de
//! profundidade de parse e de altura da AST produzida.

use super::super::ast::{Expr, ExprKind, Stmt};
use super::super::error::FogoError;
use fogueira_base::languages::{Text, tr_default};

/// Teto de reentradas somadas de `parse_expr`/`parse_statement`/
/// `parse_block` **e de cada nível da cascata de precedência**
/// (`parse_or`…`parse_postfix`): um parêntese/unário consome ~10–11
/// (`parse_expr` via `parse_or`→…→`parse_unary`/`parse_postfix`, mais
/// `parse_statement` no topo). O valor é contagem de *frames*:
/// 640 ≈ 58 parênteses — 50 níveis legítimos passam com folga e a
/// pilha de parse fica bem abaixo do estouro (frames de debug são
/// gordos; 1024 já estoura a pilha da thread de teste). Coerente com
/// a profundidade de chamada do interpretador (200): aninhamento de
/// expressão legítimo em drivers é de dezenas de níveis. Arquivo
/// problemático é pulado com log, nunca um abort (RULES.md:158-159).
/// A altura da AST produzida é limitada separadamente por
/// [`MAX_AST_HEIGHT`] (drop recursivo seguro).
pub(super) const MAX_PARSE_DEPTH: usize = 640;

/// Altura e largura máximas da AST produzida (ver
/// [`MAX_PARSE_DEPTH`]): cada reentrada a mais soma pelo menos um
/// nível de AST em parênteses/listas/mapas/unários/indexos/chamadas/
/// binary — variáveis e literais têm altura 1; uma cadeia longa de
/// um mesmo operador (ex.: 10^4 `1 + 1 + …`) não reentra em
/// `parse_expr`, mas a AST esquerda-profunda cairia recursivamente
/// no drop se não fosse rejeitada — e também no avaliador. 100 fica
/// folgado p/ drivers legítimos (≈50 níveis) e mantém o drop
/// recursivo bem abaixo do teto de pilha.
pub(super) const MAX_AST_HEIGHT: usize = 100;

/// Altura máxima da AST produzida (ver [`MAX_PARSE_DEPTH`]).
/// Erro tipado, nunca panic nem crescimento ilimitado. A medição usa
/// orçamento: para em `MAX_AST_HEIGHT` sem recursar a AST inteira —
/// uma cadeia longa de operadores binários (10^4) não estoura a pilha
/// aqui ao ser rejeitada.
pub(super) fn check_height(expr: &Expr) -> Result<(), FogoError> {
    if expr_height(expr, MAX_AST_HEIGHT) > MAX_AST_HEIGHT {
        return Err(FogoError::parse(
            tr_default(
                Text::CoreErrorFogoExprTooDeep,
                &[("limit", MAX_AST_HEIGHT.to_string())],
            ),
            expr.line,
            expr.col,
        ));
    }
    Ok(())
}

/// Altura da AST expressa (literal/variável = 1), limitada a
/// `budget + 1` (para a recursão na medição).
fn expr_height(expr: &Expr, budget: usize) -> usize {
    if budget == 0 {
        return MAX_AST_HEIGHT + 1;
    }
    let b = budget - 1;
    match &expr.kind {
        ExprKind::Nil
        | ExprKind::Bool(_)
        | ExprKind::Number(_)
        | ExprKind::Str(_)
        | ExprKind::Var(_) => 1,
        ExprKind::List(items) => 1 + items.iter().map(|e| expr_height(e, b)).max().unwrap_or(0),
        ExprKind::Map(entries) => {
            1 + entries
                .iter()
                .map(|(_, e)| expr_height(e, b))
                .max()
                .unwrap_or(0)
        }
        ExprKind::Function { body, .. } => {
            1 + body
                .iter()
                .filter_map(|s| stmt_height(s, b))
                .max()
                .unwrap_or(0)
        }
        ExprKind::Unary { expr, .. } => 1 + expr_height(expr, b),
        ExprKind::Binary { left, right, .. } | ExprKind::Logical { left, right, .. } => {
            1 + expr_height(left, b).max(expr_height(right, b))
        }
        ExprKind::Index { object, index } => 1 + expr_height(object, b).max(expr_height(index, b)),
        ExprKind::Call { callee, args } => {
            1 + expr_height(callee, b)
                .max(args.iter().map(|e| expr_height(e, b)).max().unwrap_or(0))
        }
    }
}

/// Altura da AST de um comando, limitada a `budget + 1`.
fn stmt_height(stmt: &Stmt, budget: usize) -> Option<usize> {
    if budget == 0 {
        return Some(MAX_AST_HEIGHT + 1);
    }
    let b = budget - 1;
    match stmt {
        Stmt::Assign { target, value } => {
            Some(1 + expr_height(target, b).max(expr_height(value, b)))
        }
        Stmt::FunctionDecl { body, .. } => Some(
            1 + body
                .iter()
                .filter_map(|s| stmt_height(s, b))
                .max()
                .unwrap_or(0),
        ),
        Stmt::If {
            branches,
            else_body,
        } => Some(
            1 + branches
                .iter()
                .map(|(cond, body)| {
                    expr_height(cond, b).max(
                        body.iter()
                            .filter_map(|s| stmt_height(s, b))
                            .max()
                            .unwrap_or(0),
                    )
                })
                .chain(else_body.iter().map(|body| {
                    body.iter()
                        .filter_map(|s| stmt_height(s, b))
                        .max()
                        .unwrap_or(0)
                }))
                .max()
                .unwrap_or(0),
        ),
        Stmt::While { cond, body } => Some(
            1 + expr_height(cond, b).max(
                body.iter()
                    .filter_map(|s| stmt_height(s, b))
                    .max()
                    .unwrap_or(0),
            ),
        ),
        Stmt::For { iter, body, .. } => Some(
            1 + expr_height(iter, b).max(
                body.iter()
                    .filter_map(|s| stmt_height(s, b))
                    .max()
                    .unwrap_or(0),
            ),
        ),
        Stmt::Return(Some(expr)) => Some(1 + expr_height(expr, b)),
        Stmt::Return(None) | Stmt::Break => Some(1),
        Stmt::Try { body, handler, .. } => Some(
            1 + body
                .iter()
                .chain(handler.iter())
                .filter_map(|s| stmt_height(s, b))
                .max()
                .unwrap_or(0),
        ),
        Stmt::Expr(expr) => Some(1 + expr_height(expr, b)),
    }
}
