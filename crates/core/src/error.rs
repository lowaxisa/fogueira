//! Tipo de erro unificado do núcleo.

use std::path::{Path, PathBuf};

use thiserror::Error;

/// Resultado com o erro do Fogueira.
pub type Result<T> = std::result::Result<T, FogueiraError>;

/// Erros do domínio do launcher.
#[derive(Debug, Error)]
pub enum FogueiraError {
    /// Não foi possível resolver o diretório de dados do usuário.
    #[error("não foi possível determinar o diretório de dados do usuário")]
    HomeNotFound,

    /// Erro de I/O associado a um caminho específico.
    #[error("erro de I/O em {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Falha ao (de)serializar JSON.
    #[error("erro de JSON: {0}")]
    Json(#[from] serde_json::Error),

    /// Erro genérico com mensagem descritiva.
    #[error("{0}")]
    Message(String),
}

impl FogueiraError {
    /// Cria um erro de I/O carregando o caminho de origem.
    pub fn io(path: impl AsRef<Path>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.as_ref().to_path_buf(),
            source,
        }
    }

    /// Cria um erro genérico a partir de uma mensagem.
    pub fn msg(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}
