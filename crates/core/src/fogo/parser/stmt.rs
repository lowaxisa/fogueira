//! Comandos/declarações do parser Fogo (statements).
//! Métodos de `impl Parser` — a struct e o cursor ficam em `mod.rs`.

use super::Parser;
use crate::fogo::ast::{ExprKind, Stmt};
use crate::fogo::error::FogoError;
use crate::fogo::lexer::Tok;
use crate::languages::{Text, tr_default};

impl Parser {
    pub(super) fn parse_program(&mut self) -> Result<Vec<Stmt>, FogoError> {
        let mut stmts = Vec::new();
        while !self.at(&Tok::Eof) {
            stmts.push(self.parse_statement()?);
        }
        Ok(stmts)
    }

    pub(super) fn parse_block(&mut self) -> Result<Vec<Stmt>, FogoError> {
        self.parse_block_until(false)
    }

    /// Como [`Self::parse_block`], mas para também em `except` — só o
    /// corpo de um `try`; nos demais blocos `except` é erro no lugar certo.
    pub(super) fn parse_block_until_except(&mut self) -> Result<Vec<Stmt>, FogoError> {
        self.parse_block_until(true)
    }

    pub(super) fn parse_block_until(&mut self, stop_except: bool) -> Result<Vec<Stmt>, FogoError> {
        let (line, col) = self.here();
        self.enter(line, col)?;
        let result = self.parse_block_inner(stop_except);
        self.leave();
        result
    }

    pub(super) fn parse_block_inner(&mut self, stop_except: bool) -> Result<Vec<Stmt>, FogoError> {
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

    pub(super) fn parse_statement(&mut self) -> Result<Stmt, FogoError> {
        let (line, col) = self.here();
        self.enter(line, col)?;
        let result = self.parse_statement_inner();
        self.leave();
        result
    }

    pub(super) fn parse_statement_inner(&mut self) -> Result<Stmt, FogoError> {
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

    pub(super) fn parse_function_decl(&mut self) -> Result<Stmt, FogoError> {
        self.advance();
        let name =
            self.expect_ident(|| tr_default(Text::CoreErrorFogoExpectedFunctionName, &[]))?;
        let params = self.parse_params()?;
        let body = self.parse_block()?;
        self.expect(Tok::End, || "'end'".to_string())?;
        Ok(Stmt::FunctionDecl { name, params, body })
    }

    pub(super) fn parse_params(&mut self) -> Result<Vec<String>, FogoError> {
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

    pub(super) fn parse_if(&mut self) -> Result<Stmt, FogoError> {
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

    pub(super) fn parse_while(&mut self) -> Result<Stmt, FogoError> {
        self.advance();
        let cond = self.parse_expr()?;
        self.expect(Tok::Do, || "'do'".to_string())?;
        let body = self.parse_block()?;
        self.expect(Tok::End, || "'end'".to_string())?;
        Ok(Stmt::While { cond, body })
    }

    pub(super) fn parse_try(&mut self) -> Result<Stmt, FogoError> {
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

    pub(super) fn parse_for(&mut self) -> Result<Stmt, FogoError> {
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
}
