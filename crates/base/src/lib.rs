//! Fundação compartilhada do **Fogueira**: o que não é domínio de launcher
//! nem linguagem, mas é usado pelos dois lados.
//!
//! - [`error`]     — tipo de erro unificado.
//! - [`paths`]     — resolução de diretórios de dados.
//! - [`languages`] — idiomas da UI (`languages/*.json`).
//! - [`http`]      — transporte injetável (curl padrão / reqwest).
//! - [`logging`]   — log de sessão + espelho contínuo.
//! - [`util`]      — utilitários pequenos.

pub mod error;
pub mod http;
pub mod languages;
pub mod logging;
pub mod paths;
pub mod util;

pub use error::{FogueiraError, Result};
pub use paths::Paths;
