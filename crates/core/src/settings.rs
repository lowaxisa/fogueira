//! Preferências globais do launcher, persistidas em `settings.json`.

use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

/// Preferências globais. Os campos são preenchidos com [`Default`] quando
/// ausentes no arquivo, para permitir evolução do formato sem quebrar dados
/// antigos.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Memória mínima da JVM, em MiB.
    pub memory_min_mb: u32,
    /// Memória máxima da JVM, em MiB.
    pub memory_max_mb: u32,
    /// Caminho de Java escolhido manualmente. `None` = JVM gerenciada.
    pub java_override: Option<String>,
    /// Provedor de JVM preferido para a JVM gerenciada (id do driver `runtime`).
    pub java_provider: Option<String>,
    /// Idioma da interface: id de `languages::Language` (ex.: `english`).
    pub language: String,
    /// Fechar o launcher ao iniciar o jogo.
    pub close_launcher_on_play: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            memory_min_mb: 512,
            memory_max_mb: 2048,
            java_override: None,
            java_provider: None,
            language: crate::languages::Language::English.id().to_string(),
            close_launcher_on_play: false,
        }
    }
}

impl Settings {
    /// Carrega as preferências, retornando os padrões se o arquivo não existir.
    pub fn load(paths: &Paths) -> Result<Self> {
        let path = paths.settings_file();
        if !path.exists() {
            return Ok(Self::default());
        }
        let data = fs::read_to_string(&path).map_err(|e| FogueiraError::io(&path, e))?;
        Ok(serde_json::from_str(&data)?)
    }

    /// Grava as preferências, criando a raiz se necessário.
    pub fn save(&self, paths: &Paths) -> Result<()> {
        paths.ensure_root()?;
        let path = paths.settings_file();
        let data = serde_json::to_string_pretty(self)?;
        fs::write(&path, data).map_err(|e| FogueiraError::io(&path, e))
    }
}
