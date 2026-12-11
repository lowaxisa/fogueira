//! Analisador sintático (parser) da linguagem Fogo.
//!
//! Consome a sequência de tokens e produz a AST. A gramática é guiada por
//! precedência (do menor para o maior): `or`, `and`, comparação, concatenação
//! (`..`), soma, multiplicação, unário, pós-fixo (`[...]`, `.campo`, chamada).

use super::ast::Stmt;
use super::error::FogoError;
use super::lexer::{Tok, Token};
use crate::languages::{Text, tr_default};

mod expr;
mod guards;
mod stmt;

use guards::MAX_PARSE_DEPTH;

/// Converte tokens em comandos.
pub fn parse(tokens: Vec<Token>) -> Result<Vec<Stmt>, FogoError> {
    Parser {
        tokens,
        pos: 0,
        depth: 0,
    }
    .parse_program()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    /// Reentradas ativas de `parse_expr`/`parse_statement`/`parse_block`.
    depth: usize,
}

impl Parser {
    /// Entra num nível recursivo (ponto central de reentrada).
    fn enter(&mut self, line: usize, col: usize) -> Result<(), FogoError> {
        if self.depth >= MAX_PARSE_DEPTH {
            return Err(FogoError::parse(
                tr_default(
                    Text::CoreErrorFogoExprTooDeep,
                    &[("limit", MAX_PARSE_DEPTH.to_string())],
                ),
                line,
                col,
            ));
        }
        self.depth += 1;
        Ok(())
    }

    /// Sai de um nível recursivo.
    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// Posição atual (p/ erros de profundidade no ponto de reentrada).
    fn here(&self) -> (usize, usize) {
        let t = self.peek();
        (t.line, t.col)
    }

    /// Roda `f` com um nível a mais de `depth`, restaurando-a sempre
    /// (sucesso ou erro) e verificando a altura da AST resultante.
    fn nested<T, F>(&mut self, f: F) -> Result<T, FogoError>
    where
        F: FnOnce(&mut Self) -> Result<T, FogoError>,
    {
        let (line, col) = self.here();
        self.enter(line, col)?;
        let result = f(self);
        self.leave();
        result
    }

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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fogo::lexer::tokenize;
    use crate::fogo::parser::parse;

    fn parse_source(source: &str) -> Result<Vec<Stmt>, FogoError> {
        let tokens = tokenize(source)?;
        parse(tokens)
    }

    #[test]
    fn deep_parentheses_returns_error_not_overflow() {
        let source = format!("{}1{}", "(".repeat(10_000), ")".repeat(10_000));
        let result = parse_source(&source);
        assert!(
            result.is_err(),
            "10.000 parênteses deve dar Err, não abortar"
        );
    }

    #[test]
    fn moderate_nesting_still_parses() {
        let source = format!("{}1{}", "(".repeat(50), ")".repeat(50));
        assert!(parse_source(&source).is_ok(), "50 parênteses deve parsear");
    }

    #[test]
    fn deep_list_nesting_returns_error_not_overflow() {
        let mut source = String::from("x = ");
        source.push_str(&"[".repeat(10_000));
        source.push('1');
        source.push_str(&"]".repeat(10_000));
        assert!(parse_source(&source).is_err());
    }

    #[test]
    fn deep_unary_returns_error_not_overflow() {
        let source = format!("{}1", "-".repeat(10_000));
        assert!(parse_source(&source).is_err());
    }

    #[test]
    fn moderate_list_nesting_still_parses() {
        let mut source = String::from("x = ");
        source.push_str(&"[".repeat(50));
        source.push('1');
        source.push_str(&"]".repeat(50));
        assert!(parse_source(&source).is_ok());
    }
}
