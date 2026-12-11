//! Expressões do parser Fogo (precedência e primários).
//! Métodos de `impl Parser` — a struct e o cursor ficam em `mod.rs`.

use super::Parser;
use super::guards::check_height;
use crate::fogo::ast::{BinOp, Expr, ExprKind, LogicalOp, UnaryOp};
use crate::fogo::error::FogoError;
use crate::fogo::lexer::Tok;
use crate::languages::{Text, tr_default};

impl Parser {
    pub(super) fn parse_expr(&mut self) -> Result<Expr, FogoError> {
        let (line, col) = self.here();
        self.enter(line, col)?;
        let result = self.parse_or();
        self.leave();
        let expr = result?;
        check_height(&expr)?;
        Ok(expr)
    }

    pub(super) fn parse_or(&mut self) -> Result<Expr, FogoError> {
        // Cada nível da cascata de precedência conta como reentrada:
        // são ~9 frames por parêntese/unário, e 256 × 9 já estoura a
        // pilha de teste em debug — o orçamento é de frames, não de
        // construções sintáticas.
        self.nested(|p| p.parse_or_inner())
    }

    pub(super) fn parse_or_inner(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_and(&mut self) -> Result<Expr, FogoError> {
        self.nested(|p| p.parse_and_inner())
    }

    pub(super) fn parse_and_inner(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_comparison(&mut self) -> Result<Expr, FogoError> {
        self.nested(|p| p.parse_comparison_inner())
    }

    pub(super) fn parse_comparison_inner(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_concat(&mut self) -> Result<Expr, FogoError> {
        self.nested(|p| p.parse_concat_inner())
    }

    pub(super) fn parse_concat_inner(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_sum(&mut self) -> Result<Expr, FogoError> {
        self.nested(|p| p.parse_sum_inner())
    }

    pub(super) fn parse_sum_inner(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_product(&mut self) -> Result<Expr, FogoError> {
        self.nested(|p| p.parse_product_inner())
    }

    pub(super) fn parse_product_inner(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_unary(&mut self) -> Result<Expr, FogoError> {
        self.nested(|p| p.parse_unary_inner())
    }

    pub(super) fn parse_unary_inner(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_postfix(&mut self) -> Result<Expr, FogoError> {
        self.nested(|p| p.parse_postfix_inner())
    }

    pub(super) fn parse_postfix_inner(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_args(&mut self) -> Result<Vec<Expr>, FogoError> {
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

    pub(super) fn parse_primary(&mut self) -> Result<Expr, FogoError> {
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

    pub(super) fn parse_list_items(&mut self) -> Result<Vec<Expr>, FogoError> {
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

    pub(super) fn parse_map_items(&mut self) -> Result<Vec<(String, Expr)>, FogoError> {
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
