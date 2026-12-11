//! Tipo de erro unificado do núcleo.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::languages::{Text, tr_default};

/// Resultado com o erro do Fogueira.
pub type Result<T> = std::result::Result<T, FogueiraError>;

/// Erros do domínio do launcher.
///
/// As variantes estruturais (`HomeNotFound`/`Io`/`Json`) exibem no
/// idioma padrão descoberto em disco (ver [`crate::languages::tr_default`]):
/// não têm `Paths` na exibição. Mensagens específicas de operação nascem
/// localizadas via [`crate::languages::err`] (com `Paths`) ou
/// `err_default`, já resolvidas na criação e transportadas por
/// [`FogueiraError::Message`].
#[derive(Debug)]
pub enum FogueiraError {
    /// Não foi possível resolver o diretório de dados do usuário.
    HomeNotFound,

    /// Erro de I/O associado a um caminho específico.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    /// Falha ao (de)serializar JSON.
    Json(serde_json::Error),

    /// Erro genérico com mensagem descritiva (já localizada na criação).
    Message(String),
}

impl fmt::Display for FogueiraError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HomeNotFound => {
                write!(f, "{}", tr_default(Text::CoreErrorHomeNotFound, &[]))
            }
            Self::Io { path, source } => write!(
                f,
                "{}",
                tr_default(
                    Text::CoreErrorIoPath,
                    &[
                        ("path", path.display().to_string()),
                        ("error", source.to_string()),
                    ],
                )
            ),
            Self::Json(error) => write!(
                f,
                "{}",
                tr_default(Text::CoreErrorJson, &[("error", error.to_string())])
            ),
            Self::Message(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for FogueiraError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for FogueiraError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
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
