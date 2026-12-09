//! Erros da sub-linguagem Fogo (léxico, sintaxe e execução).

use thiserror::Error;

/// Erro de Fogo, com posição de origem.
#[derive(Debug, Clone, Error)]
#[error("{kind} na linha {line}, coluna {col}: {message}")]
pub struct FogoError {
    /// Categoria do erro (`léxico`, `sintaxe`, `execução`).
    pub kind: &'static str,
    /// Mensagem legível.
    pub message: String,
    /// Linha (base 1).
    pub line: usize,
    /// Coluna (base 1).
    pub col: usize,
}

impl FogoError {
    /// Erro de uma categoria qualquer.
    pub fn new(kind: &'static str, message: impl Into<String>, line: usize, col: usize) -> Self {
        Self {
            kind,
            message: message.into(),
            line,
            col,
        }
    }

    /// Erro léxico.
    pub fn lex(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self::new("erro léxico", message, line, col)
    }

    /// Erro de sintaxe.
    pub fn parse(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self::new("erro de sintaxe", message, line, col)
    }

    /// Erro de execução.
    pub fn runtime(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self::new("erro de execução", message, line, col)
    }

    /// Preenche a posição quando ainda desconhecida (linha 0).
    pub fn at(mut self, line: usize, col: usize) -> Self {
        if self.line == 0 {
            self.line = line;
            self.col = col;
        }
        self
    }
}
