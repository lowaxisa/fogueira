//! Preferências **por usuário**, persistidas em
//! `users/<username>/settings.json` (sem conta ativa, no legado
//! `<root>/settings.json`). Cada conta tem as suas: trocar de usuário
//! troca as configurações junto, sem vazar valores de outra conta.

use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

/// Preferências do usuário atual. Os campos são preenchidos com [`Default`]
/// quando ausentes no arquivo, para permitir evolução do formato sem quebrar
/// dados antigos.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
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
            java_override: None,
            java_provider: None,
            language: crate::languages::Language::English.id().to_string(),
            close_launcher_on_play: false,
        }
    }
}

impl Settings {
    /// Carrega as preferências do usuário dado, retornando os padrões se o
    /// arquivo dele não existir. `owner = None` lê o legado da raiz (só
    /// enquanto nenhuma conta existe).
    pub fn load_for(paths: &Paths, owner: Option<&str>) -> Result<Self> {
        let path = paths.settings_file_for(owner);
        if !path.exists() {
            return Ok(Self::default());
        }
        let data = fs::read_to_string(&path).map_err(|e| FogueiraError::io(&path, e))?;
        Ok(serde_json::from_str(&data)?)
    }

    /// Grava as preferências do usuário dado, criando a pasta dele se
    /// necessário.
    pub fn save_for(&self, paths: &Paths, owner: Option<&str>) -> Result<()> {
        let path = paths.settings_file_for(owner);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
        }
        let data = serde_json::to_string_pretty(self)?;
        fs::write(&path, data).map_err(|e| FogueiraError::io(&path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_sao_isoladas_por_usuario() {
        let root =
            std::env::temp_dir().join(format!("fogueira-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);
        let alice = "alice";
        let bob = "bob";

        // Sem conta: legado na raiz.
        let legacy = Settings {
            java_provider: Some("temurin".to_string()),
            ..Settings::default()
        };
        legacy.save_for(&paths, None).expect("grava legado");
        assert_eq!(
            Settings::load_for(&paths, None)
                .expect("lê legado")
                .java_provider
                .as_deref(),
            Some("temurin")
        );

        // Usuário novo NÃO herda o legado da raiz (nem do outro usuário).
        assert_eq!(
            Settings::load_for(&paths, Some(alice))
                .expect("alice default")
                .java_provider,
            None
        );

        let a = Settings {
            java_provider: Some("graalvm".to_string()),
            language: "portuguese-brazil".to_string(),
            ..Settings::default()
        };
        a.save_for(&paths, Some(alice)).expect("grava alice");
        let b = Settings {
            java_provider: Some("openj9".to_string()),
            ..Settings::default()
        };
        b.save_for(&paths, Some(bob)).expect("grava bob");

        let loaded_a = Settings::load_for(&paths, Some(alice)).expect("relê alice");
        assert_eq!(loaded_a.java_provider.as_deref(), Some("graalvm"));
        assert_eq!(loaded_a.language, "portuguese-brazil");
        let loaded_b = Settings::load_for(&paths, Some(bob)).expect("relê bob");
        assert_eq!(loaded_b.java_provider.as_deref(), Some("openj9"));
        assert_eq!(loaded_b.language, Settings::default().language);

        let _ = std::fs::remove_dir_all(&root);
    }
}
