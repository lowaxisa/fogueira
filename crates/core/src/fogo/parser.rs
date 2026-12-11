//! Analisador sintático (parser) da linguagem Fogo.
//!
//! Consome a sequência de tokens e produz a AST. A gramática é guiada por
//! precedência (do menor para o maior): `or`, `and`, comparação, concatenação
//! (`..`), soma, multiplicação, unário, pós-fixo (`[...]`, `.campo`, chamada).

use super::ast::{BinOp, Expr, ExprKind, LogicalOp, Stmt, UnaryOp};
use super::error::FogoError;
use super::lexer::{Tok, Token};
use crate::languages::{Text, tr_default};

/// Converte tokens em comandos.
pub fn parse(tokens: Vec<Token>) -> Result<Vec<Stmt>, FogoError> {
    Parser { tokens, pos: 0 }.parse_program()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn at(&self, tok: &Tok) -> bool {
        &self.peek().tok == tok
    }

    fn next_is_ident(&self) -> bool {
        matches!(
            self.tokens.get(self.pos + 1).map(|t| &t.tok),
            Some(Tok::Ident(_))
        )
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.at(tok) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, tok: Tok, what: impl FnOnce() -> String) -> Result<Token, FogoError> {
        if self.at(&tok) {
            Ok(self.advance())
        } else {
            let t = self.peek();
            Err(FogoError::parse(
                tr_default(
                    Text::CoreErrorFogoExpected,
                    &[("what", what()), ("found", format!("{:?}", t.tok))],
                ),
                t.line,
                t.col,
            ))
        }
    }

    fn expect_ident(&mut self, what: impl FnOnce() -> String) -> Result<String, FogoError> {
        let t = self.peek().clone();
        match t.tok {
            Tok::Ident(name) => {
                self.advance();
                Ok(name)
            }
            // `try`/`except` como nome (campo, chave de mapa, parâmetro)
            // não quebram drivers antigos que os usavam como identificador.
            Tok::Try => {
                self.advance();
                Ok("try".to_string())
            }
            Tok::Except => {
                self.advance();
                Ok("except".to_string())
            }
            other => Err(FogoError::parse(
                tr_default(
                    Text::CoreErrorFogoExpected,
                    &[("what", what()), ("found", format!("{other:?}"))],
                ),
                t.line,
                t.col,
            )),
        }
    }

    fn parse_program(&mut self) -> Result<Vec<Stmt>, FogoError> {
        let mut stmts = Vec::new();
        while !self.at(&Tok::Eof) {
            stmts.push(self.parse_statement()?);
        }
        Ok(stmts)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, FogoError> {
        self.parse_block_until(false)
    }

    /// Como [`Self::parse_block`], mas para também em `except` — só o
    /// corpo de um `try`; nos demais blocos `except` é erro no lugar certo.
    fn parse_block_until_except(&mut self) -> Result<Vec<Stmt>, FogoError> {
        self.parse_block_until(true)
    }

    fn parse_block_until(&mut self, stop_except: bool) -> Result<Vec<Stmt>, FogoError> {
        let mut stmts = Vec::new();
        while !matches!(
            self.peek().tok,
            Tok::End | Tok::Else | Tok::Elseif | Tok::Eof
        ) && !(stop_except && self.at(&Tok::Except))
        {
            stmts.push(self.parse_statement()?);
        }
        Ok(stmts)
    }

    fn parse_statement(&mut self) -> Result<Stmt, FogoError> {
        if self.at(&Tok::Function) && self.next_is_ident() {
            return self.parse_function_decl();
        }
        match self.peek().tok.clone() {
            Tok::If => self.parse_if(),
            Tok::While => self.parse_while(),
            Tok::Try => self.parse_try(),
            Tok::For => self.parse_for(),
            Tok::Return => {
                self.advance();
                if matches!(
                    self.peek().tok,
                    Tok::End | Tok::Else | Tok::Elseif | Tok::Except | Tok::Eof
                ) {
                    Ok(Stmt::Return(None))
                } else {
                    Ok(Stmt::Return(Some(self.parse_expr()?)))
                }
            }
            Tok::Break => {
                self.advance();
                Ok(Stmt::Break)
            }
            _ => {
                let expr = self.parse_expr()?;
                if self.at(&Tok::Assign) {
                    self.advance();
                    if !matches!(expr.kind, ExprKind::Var(_) | ExprKind::Index { .. }) {
                        return Err(FogoError::parse(
                            tr_default(Text::CoreErrorFogoInvalidAssignTarget, &[]),
                            expr.line,
                            expr.col,
                        ));
                    }
                    let value = self.parse_expr()?;
                    Ok(Stmt::Assign {
                        target: expr,
                        value,
                    })
                } else {
                    Ok(Stmt::Expr(expr))
                }
            }
        }
    }

    fn parse_function_decl(&mut self) -> Result<Stmt, FogoError> {
        self.advance();
        let name =
            self.expect_ident(|| tr_default(Text::CoreErrorFogoExpectedFunctionName, &[]))?;
        let params = self.parse_params()?;
        let body = self.parse_block()?;
        self.expect(Tok::End, || "'end'".to_string())?;
        Ok(Stmt::FunctionDecl { name, params, body })
    }

    fn parse_params(&mut self) -> Result<Vec<String>, FogoError> {
        self.expect(Tok::LParen, || "'('".to_string())?;
        let mut params = Vec::new();
        if !self.at(&Tok::RParen) {
            loop {
                params.push(
                    self.expect_ident(|| tr_default(Text::CoreErrorFogoExpectedParameter, &[]))?,
                );
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
        }
        self.expect(Tok::RParen, || "')'".to_string())?;
        Ok(params)
    }

    fn parse_if(&mut self) -> Result<Stmt, FogoError> {
        self.advance();
        let mut branches = Vec::new();
        let cond = self.parse_expr()?;
        self.expect(Tok::Then, || "'then'".to_string())?;
        let body = self.parse_block()?;
        branches.push((cond, body));

        while self.at(&Tok::Elseif) {
            self.advance();
            let cond = self.parse_expr()?;
            self.expect(Tok::Then, || "'then'".to_string())?;
            let body = self.parse_block()?;
            branches.push((cond, body));
        }

        let else_body = if self.eat(&Tok::Else) {
            Some(self.parse_block()?)
        } else {
            None
        };
        self.expect(Tok::End, || "'end'".to_string())?;
        Ok(Stmt::If {
            branches,
            else_body,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, FogoError> {
        self.advance();
        let cond = self.parse_expr()?;
        self.expect(Tok::Do, || "'do'".to_string())?;
        let body = self.parse_block()?;
        self.expect(Tok::End, || "'end'".to_string())?;
        Ok(Stmt::While { cond, body })
    }

    fn parse_try(&mut self) -> Result<Stmt, FogoError> {
        self.advance();
        let body = self.parse_block_until_except()?;
        let except_line = self.peek().line;
        self.expect(Tok::Except, || "'except'".to_string())?;
        // Nome do erro só na mesma linha do `except` — senão o primeiro
        // Ident do tratador (ex.: `log.info(...)`) seria consumido.
        let error_name = match &self.peek().tok {
            Tok::Ident(name) if self.peek().line == except_line => {
                let name = name.clone();
                self.advance();
                Some(name)
            }
            _ => None,
        };
        let handler = self.parse_block()?;
        self.expect(Tok::End, || "'end'".to_string())?;
        Ok(Stmt::Try {
            body,
            error_name,
            handler,
        })
    }

    fn parse_for(&mut self) -> Result<Stmt, FogoError> {
        self.advance();
        let mut names =
            vec![self.expect_ident(|| tr_default(Text::CoreErrorFogoExpectedLoopVariable, &[]))?];
        if self.eat(&Tok::Comma) {
            names.push(
                self.expect_ident(|| {
                    tr_default(Text::CoreErrorFogoExpectedSecondLoopVariable, &[])
                })?,
            );
        }
        self.expect(Tok::In, || "'in'".to_string())?;
        let iter = self.parse_expr()?;
        self.expect(Tok::Do, || "'do'".to_string())?;
        let body = self.parse_block()?;
        self.expect(Tok::End, || "'end'".to_string())?;
        Ok(Stmt::For { names, iter, body })
    }

    fn parse_expr(&mut self) -> Result<Expr, FogoError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, FogoError> {
        let mut left = self.parse_and()?;
        while self.at(&Tok::Or) {
            let (line, col) = (self.peek().line, self.peek().col);
            self.advance();
            let right = self.parse_and()?;
            left = Expr {
                kind: ExprKind::Logical {
                    op: LogicalOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
                col,
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, FogoError> {
        let mut left = self.parse_comparison()?;
        while self.at(&Tok::And) {
            let (line, col) = (self.peek().line, self.peek().col);
            self.advance();
            let right = self.parse_comparison()?;
            left = Expr {
                kind: ExprKind::Logical {
                    op: LogicalOp::And,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
                col,
            };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, FogoError> {
        let mut left = self.parse_concat()?;
        loop {
            let op = match self.peek().tok {
                Tok::Eq => BinOp::Eq,
                Tok::Ne => BinOp::Ne,
                Tok::Lt => BinOp::Lt,
                Tok::Le => BinOp::Le,
                Tok::Gt => BinOp::Gt,
                Tok::Ge => BinOp::Ge,
                _ => break,
            };
            let (line, col) = (self.peek().line, self.peek().col);
            self.advance();
            let right = self.parse_concat()?;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
                col,
            };
        }
        Ok(left)
    }

    fn parse_concat(&mut self) -> Result<Expr, FogoError> {
        let mut left = self.parse_sum()?;
        while self.at(&Tok::DotDot) {
            let (line, col) = (self.peek().line, self.peek().col);
            self.advance();
            let right = self.parse_sum()?;
            left = Expr {
                kind: ExprKind::Binary {
                    op: BinOp::Concat,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
                col,
            };
        }
        Ok(left)
    }

    fn parse_sum(&mut self) -> Result<Expr, FogoError> {
        let mut left = self.parse_product()?;
        loop {
            let op = match self.peek().tok {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => break,
            };
            let (line, col) = (self.peek().line, self.peek().col);
            self.advance();
            let right = self.parse_product()?;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
                col,
            };
        }
        Ok(left)
    }

    fn parse_product(&mut self) -> Result<Expr, FogoError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek().tok {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Mod,
                _ => break,
            };
            let (line, col) = (self.peek().line, self.peek().col);
            self.advance();
            let right = self.parse_unary()?;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
                col,
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, FogoError> {
        let (line, col) = (self.peek().line, self.peek().col);
        let op = match self.peek().tok {
            Tok::Not => Some(UnaryOp::Not),
            Tok::Minus => Some(UnaryOp::Neg),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr {
                kind: ExprKind::Unary {
                    op,
                    expr: Box::new(expr),
                },
                line,
                col,
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, FogoError> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.at(&Tok::Dot) {
                let (line, col) = (self.peek().line, self.peek().col);
                self.advance();
                let field =
                    self.expect_ident(|| tr_default(Text::CoreErrorFogoExpectedFieldName, &[]))?;
                expr = Expr {
                    kind: ExprKind::Index {
                        object: Box::new(expr),
                        index: Box::new(Expr {
                            kind: ExprKind::Str(field),
                            line,
                            col,
                        }),
                    },
                    line,
                    col,
                };
            } else if self.at(&Tok::LBracket) {
                let (line, col) = (self.peek().line, self.peek().col);
                self.advance();
                let index = self.parse_expr()?;
                self.expect(Tok::RBracket, || "']'".to_string())?;
                expr = Expr {
                    kind: ExprKind::Index {
                        object: Box::new(expr),
                        index: Box::new(index),
                    },
                    line,
                    col,
                };
            } else if self.at(&Tok::LParen) {
                let (line, col) = (self.peek().line, self.peek().col);
                self.advance();
                let args = self.parse_args()?;
                expr = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(expr),
                        args,
                    },
                    line,
                    col,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_args(&mut self) -> Result<Vec<Expr>, FogoError> {
        let mut args = Vec::new();
        if !self.at(&Tok::RParen) {
            loop {
                args.push(self.parse_expr()?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
        }
        self.expect(Tok::RParen, || "')'".to_string())?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr, FogoError> {
        let t = self.peek().clone();
        let (line, col) = (t.line, t.col);
        let kind = match t.tok {
            Tok::Number(n) => {
                self.advance();
                ExprKind::Number(n)
            }
            Tok::Str(s) => {
                self.advance();
                ExprKind::Str(s)
            }
            Tok::Nil => {
                self.advance();
                ExprKind::Nil
            }
            Tok::True => {
                self.advance();
                ExprKind::Bool(true)
            }
            Tok::False => {
                self.advance();
                ExprKind::Bool(false)
            }
            Tok::Ident(name) => {
                self.advance();
                ExprKind::Var(name)
            }
            Tok::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(Tok::RParen, || "')'".to_string())?;
                return Ok(expr);
            }
            Tok::LBracket => {
                self.advance();
                let items = self.parse_list_items()?;
                self.expect(Tok::RBracket, || "']'".to_string())?;
                ExprKind::List(items)
            }
            Tok::LBrace => {
                self.advance();
                let entries = self.parse_map_items()?;
                self.expect(Tok::RBrace, || "'}'".to_string())?;
                ExprKind::Map(entries)
            }
            Tok::Function => {
                self.advance();
                let params = self.parse_params()?;
                let body = self.parse_block()?;
                self.expect(Tok::End, || "'end'".to_string())?;
                ExprKind::Function { params, body }
            }
            other => {
                return Err(FogoError::parse(
                    tr_default(
                        Text::CoreErrorFogoUnexpectedExpression,
                        &[("found", format!("{other:?}"))],
                    ),
                    line,
                    col,
                ));
            }
        };
        Ok(Expr { kind, line, col })
    }

    fn parse_list_items(&mut self) -> Result<Vec<Expr>, FogoError> {
        let mut items = Vec::new();
        if !self.at(&Tok::RBracket) {
            loop {
                items.push(self.parse_expr()?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
                if self.at(&Tok::RBracket) {
                    break;
                }
            }
        }
        Ok(items)
    }

    fn parse_map_items(&mut self) -> Result<Vec<(String, Expr)>, FogoError> {
        let mut entries = Vec::new();
        if !self.at(&Tok::RBrace) {
            loop {
                let t = self.peek().clone();
                let key = match t.tok {
                    Tok::Ident(name) => name,
                    Tok::Try => "try".to_string(),
                    Tok::Except => "except".to_string(),
                    Tok::Str(s) => s,
                    other => {
                        return Err(FogoError::parse(
                            tr_default(
                                Text::CoreErrorFogoMapKeyExpected,
                                &[("found", format!("{other:?}"))],
                            ),
                            t.line,
                            t.col,
                        ));
                    }
                };
                self.advance();
                self.expect(Tok::Assign, || {
                    tr_default(Text::CoreErrorFogoMapSeparator, &[])
                })?;
                let value = self.parse_expr()?;
                entries.push((key, value));
                if !self.eat(&Tok::Comma) {
                    break;
                }
                if self.at(&Tok::RBrace) {
                    break;
                }
            }
        }
        Ok(entries)
    }
}
