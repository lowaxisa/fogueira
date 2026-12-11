//! Analisador léxico da linguagem Fogo.

use super::error::FogoError;
use fogueira_base::languages::{Text, tr_default};

/// Token da linguagem.
#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Number(f64),
    Str(String),
    Ident(String),
    Function,
    If,
    Then,
    Elseif,
    Else,
    End,
    While,
    Do,
    For,
    In,
    Return,
    Break,
    Try,
    Except,
    And,
    Or,
    Not,
    Nil,
    True,
    False,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Dot,
    DotDot,
    Assign,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eof,
}

/// Token com posição.
#[derive(Debug, Clone)]
pub struct Token {
    /// Token.
    pub tok: Tok,
    /// Linha (base 1).
    pub line: usize,
    /// Coluna (base 1).
    pub col: usize,
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
}

impl Lexer {
    fn new(src: &str) -> Self {
        Self {
            chars: src.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn tokenize(mut self) -> Result<Vec<Token>, FogoError> {
        let mut out = Vec::new();
        loop {
            self.skip_trivia();
            let (line, col) = (self.line, self.col);
            let Some(c) = self.peek() else {
                out.push(Token {
                    tok: Tok::Eof,
                    line,
                    col,
                });
                return Ok(out);
            };

            let tok = if c.is_ascii_digit() {
                self.number()?
            } else if c == '"' || c == '\'' {
                Tok::Str(self.string(c)?)
            } else if c.is_alphabetic() || c == '_' {
                self.ident()
            } else {
                self.symbol()?
            };
            out.push(Token { tok, line, col });
        }
    }

    fn skip_trivia(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some('/') if self.peek_at(1) == Some('/') => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                }
                _ => break,
            }
        }
    }

    fn number(&mut self) -> Result<Tok, FogoError> {
        let (line, col) = (self.line, self.col);
        let mut text = String::new();
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            if let Some(c) = self.bump() {
                text.push(c);
            }
        }
        if self.peek() == Some('.') && matches!(self.peek_at(1), Some(c) if c.is_ascii_digit()) {
            if let Some(c) = self.bump() {
                text.push(c);
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                if let Some(c) = self.bump() {
                    text.push(c);
                }
            }
        }
        text.parse::<f64>().map(Tok::Number).map_err(|_| {
            FogoError::lex(
                tr_default(Text::CoreErrorFogoInvalidNumber, &[("text", text)]),
                line,
                col,
            )
        })
    }

    fn string(&mut self, quote: char) -> Result<String, FogoError> {
        let (line, col) = (self.line, self.col);
        self.bump();
        let mut text = String::new();
        loop {
            match self.bump() {
                None => {
                    return Err(FogoError::lex(
                        tr_default(Text::CoreErrorFogoUnterminatedString, &[]),
                        line,
                        col,
                    ));
                }
                Some('\n') => {
                    return Err(FogoError::lex(
                        tr_default(Text::CoreErrorFogoUnterminatedString, &[]),
                        line,
                        col,
                    ));
                }
                Some(c) if c == quote => return Ok(text),
                Some('\\') => match self.bump() {
                    Some('n') => text.push('\n'),
                    Some('t') => text.push('\t'),
                    Some('r') => text.push('\r'),
                    Some('\\') => text.push('\\'),
                    Some('"') => text.push('"'),
                    Some('\'') => text.push('\''),
                    Some(other) => text.push(other),
                    None => {
                        return Err(FogoError::lex(
                            tr_default(Text::CoreErrorFogoUnterminatedString, &[]),
                            line,
                            col,
                        ));
                    }
                },
                Some(c) => text.push(c),
            }
        }
    }

    fn ident(&mut self) -> Tok {
        let mut text = String::new();
        while matches!(self.peek(), Some(c) if c.is_alphanumeric() || c == '_') {
            if let Some(c) = self.bump() {
                text.push(c);
            }
        }
        match text.as_str() {
            "function" => Tok::Function,
            "if" => Tok::If,
            "then" => Tok::Then,
            "elseif" => Tok::Elseif,
            "else" => Tok::Else,
            "end" => Tok::End,
            "while" => Tok::While,
            "do" => Tok::Do,
            "for" => Tok::For,
            "in" => Tok::In,
            "return" => Tok::Return,
            "break" => Tok::Break,
            "try" => Tok::Try,
            "except" => Tok::Except,
            "and" => Tok::And,
            "or" => Tok::Or,
            "not" => Tok::Not,
            "nil" => Tok::Nil,
            "true" => Tok::True,
            "false" => Tok::False,
            _ => Tok::Ident(text),
        }
    }

    fn symbol(&mut self) -> Result<Tok, FogoError> {
        let (line, col) = (self.line, self.col);
        let Some(c) = self.bump() else {
            return Err(FogoError::lex(
                tr_default(
                    Text::CoreErrorFogoUnexpectedChar,
                    &[("char", "EOF".to_string())],
                ),
                line,
                col,
            ));
        };
        let tok = match c {
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            '[' => Tok::LBracket,
            ']' => Tok::RBracket,
            '{' => Tok::LBrace,
            '}' => Tok::RBrace,
            ',' => Tok::Comma,
            '+' => Tok::Plus,
            '-' => Tok::Minus,
            '*' => Tok::Star,
            '/' => Tok::Slash,
            '%' => Tok::Percent,
            '.' => {
                if self.peek() == Some('.') {
                    self.bump();
                    Tok::DotDot
                } else {
                    Tok::Dot
                }
            }
            '=' => {
                if self.peek() == Some('=') {
                    self.bump();
                    Tok::Eq
                } else {
                    Tok::Assign
                }
            }
            '!' => {
                if self.peek() == Some('=') {
                    self.bump();
                    Tok::Ne
                } else {
                    return Err(FogoError::lex(
                        tr_default(
                            Text::CoreErrorFogoUnexpectedChar,
                            &[("char", "!".to_string())],
                        ),
                        line,
                        col,
                    ));
                }
            }
            '<' => {
                if self.peek() == Some('=') {
                    self.bump();
                    Tok::Le
                } else {
                    Tok::Lt
                }
            }
            '>' => {
                if self.peek() == Some('=') {
                    self.bump();
                    Tok::Ge
                } else {
                    Tok::Gt
                }
            }
            other => {
                return Err(FogoError::lex(
                    tr_default(
                        Text::CoreErrorFogoUnexpectedChar,
                        &[("char", other.to_string())],
                    ),
                    line,
                    col,
                ));
            }
        };
        Ok(tok)
    }
}

/// Converte o código-fonte em uma sequência de tokens.
pub fn tokenize(src: &str) -> Result<Vec<Token>, FogoError> {
    Lexer::new(src).tokenize()
}
