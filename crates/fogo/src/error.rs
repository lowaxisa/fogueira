//! Erros da sub-linguagem Fogo (léxico, sintaxe e execução).

use std::fmt;

use fogueira_base::languages::{Text, tr_default};

/// Categoria do erro de Fogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FogoErrorKind {
    /// Erro léxico.
    Lex,
    /// Erro de sintaxe.
    Parse,
    /// Erro de execução.
    Runtime,
}

impl FogoErrorKind {
    fn text(self) -> Text {
        match self {
            Self::Lex => Text::CoreErrorFogoKindLex,
            Self::Parse => Text::CoreErrorFogoKindParse,
            Self::Runtime => Text::CoreErrorFogoKindRuntime,
        }
    }
}

/// Erro de Fogo, com posição de origem.
#[derive(Debug, Clone)]
pub struct FogoError {
    /// Categoria do erro.
    pub kind: FogoErrorKind,
    /// Mensagem legível (já localizada na construção).
    pub message: String,
    /// Linha (base 1).
    pub line: usize,
    /// Coluna (base 1).
    pub col: usize,
    /// Erro de limite do sandbox (passos/profundidade): não pode ser
    /// capturado por `try`, senão o laço reinicia o orçamento para sempre.
    pub uncatchable: bool,
}

impl fmt::Display for FogoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = tr_default(self.kind.text(), &[]);
        write!(
            f,
            "{}",
            tr_default(
                Text::CoreErrorFogoAt,
                &[
                    ("kind", kind),
                    ("line", self.line.to_string()),
                    ("col", self.col.to_string()),
                    ("message", self.message.clone()),
                ],
            )
        )
    }
}

impl std::error::Error for FogoError {}

impl FogoError {
    /// Erro de uma categoria qualquer.
    pub fn new(kind: FogoErrorKind, message: impl Into<String>, line: usize, col: usize) -> Self {
        Self {
            kind,
            message: message.into(),
            line,
            col,
            uncatchable: false,
        }
    }

    /// Erro de limite do sandbox: `try` não captura (vaza até a borda).
    pub fn limit(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self {
            uncatchable: true,
            ..Self::runtime(message, line, col)
        }
    }

    /// Erro léxico.
    pub fn lex(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self::new(FogoErrorKind::Lex, message, line, col)
    }

    /// Erro de sintaxe.
    pub fn parse(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self::new(FogoErrorKind::Parse, message, line, col)
    }

    /// Erro de execução.
    pub fn runtime(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self::new(FogoErrorKind::Runtime, message, line, col)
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
