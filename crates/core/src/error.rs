//! Tipo de erro unificado do núcleo.

use std::path::{Path, PathBuf};

use thiserror::Error;

/// Resultado com o erro do Fogueira.
pub type Result<T> = std::result::Result<T, FogueiraError>;

/// Erros do domínio do launcher.
///
/// As variantes estruturais (`HomeNotFound`/`Io`/`Json`) exibem no idioma
/// padrão (inglês): não têm `Paths` para resolver o idioma na exibição.
/// Mensagens específicas de operação devem nascer localizadas via
/// [`crate::languages::err`] (com `Paths`) ou `err_default`, já resolvidas
/// na criação e transportadas por [`FogueiraError::Message`].
#[derive(Debug, Error)]
pub enum FogueiraError {
    /// Não foi possível resolver o diretório de dados do usuário.
    #[error("could not determine the user data directory")]
    HomeNotFound,

    /// Erro de I/O associado a um caminho específico.
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Falha ao (de)serializar JSON.
    #[error("JSON error: {0}")]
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
