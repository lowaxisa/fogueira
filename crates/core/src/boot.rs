//! Boot: semeia os **defaults desta versão do executável** na pasta de dados
//! — drivers `.f`, idiomas (`languages/*.json`, base dos textos) e as
//! configurações padrão (`settings.json`) — só onde ainda não existirem.
//!
//! Regra única: tudo que é padrão/embutido é semeado no boot e passa a viver
//! em disco. Nada disso vem embutido no runtime além dos conteúdos usados
//! aqui para escrever esses arquivos na primeira execução; depois, o resto
//! do código só lê do disco (com fallback de defaults ao carregar, por
//! robustez contra arquivos apagados/corrompidos).

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;
use crate::settings::Settings;

/// Garante os defaults (drivers + idiomas + configurações padrão) na raiz de
/// dados. Idempotente; nunca sobrescreve arquivos do usuário.
pub fn ensure_defaults(paths: &Paths) -> Result<()> {
    crate::drivers::ensure_default_drivers(paths)?;
    crate::languages::ensure_language_files(paths)?;
    ensure_default_settings(paths)?;
    Ok(())
}

/// Semeia `settings.json` com as configurações padrão, se ainda não existir.
pub fn ensure_default_settings(paths: &Paths) -> Result<()> {
    let path = paths.settings_file();
    if path.exists() {
        return Ok(());
    }
    paths.ensure_root()?;
    let data = serde_json::to_string_pretty(&Settings::default())?;
    std::fs::write(&path, data).map_err(|e| FogueiraError::io(&path, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semeia_settings_padrao_sem_sobrescrever() {
        let root = std::env::temp_dir().join(format!("fogueira-boot-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);

        ensure_defaults(&paths).expect("semeia defaults");
        let settings_path = paths.settings_file();
        assert!(settings_path.exists(), "settings.json semeado");
        let seeded = Settings::load(&paths).expect("settings semeado carrega");
        assert_eq!(seeded.language, Settings::default().language);
        assert_eq!(seeded.memory_max_mb, Settings::default().memory_max_mb);

        // Edição do usuário é preservada.
        std::fs::write(&settings_path, "{\"language\":\"pt-BR\"}").expect("edita settings");
        ensure_defaults(&paths).expect("segundo boot é no-op");
        let kept = std::fs::read_to_string(&settings_path).expect("relê settings");
        assert!(kept.contains("pt-BR"), "arquivo do usuário intacto: {kept}");

        let _ = std::fs::remove_dir_all(&root);
    }
}
