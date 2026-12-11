//! Boot: semeia os **defaults desta versão do executável** na pasta de dados
//! — drivers `.f` (em `drivers/`) e idiomas (`languages/*.json`, base dos
//! textos) — só onde ainda não existirem.
//!
//! Regra única: tudo que é padrão/embutido é semeado no boot e passa a viver
//! em disco. Nada disso vem embutido no runtime além dos conteúdos usados
//! aqui para escrever esses arquivos na primeira execução; depois, o resto
//! do código só lê do disco (com fallback de defaults ao carregar, por
//! robustez contra arquivos apagados/corrompidos). As configurações são
//! **por usuário** e não são semeadas: usuário sem arquivo usa os padrões
//! em memória até salvar as suas.
//!
//! Por último, as **rotinas** (`drivers/routines/`, categoria `routines`)
//! rodam: todo `boot(ctx)` declarado é chamado sempre no boot (serviço
//! de background — é lá que mora qualquer migração de formato, nunca no
//! núcleo). Ver `drivers::run_routines_boot`.

use crate::error::Result;
use crate::paths::Paths;

/// Garante os defaults (drivers + idiomas) na raiz de dados e roda as
/// rotinas de boot. Idempotente; nunca sobrescreve arquivos do usuário
/// (rotinas podem migrar formatos — a regra é delas, em `drivers/routines/`).
pub fn ensure_defaults(paths: &Paths) -> Result<()> {
    crate::drivers::ensure_default_drivers(paths)?;
    crate::languages::ensure_language_files(paths)?;
    crate::drivers::run_routines_boot(paths);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semeia_drivers_e_idiomas_sem_sobrescrever() {
        let root = std::env::temp_dir().join(format!("fogueira-boot-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);

        ensure_defaults(&paths).expect("semeia defaults");
        let driver = paths.drivers_dir().join("sources").join("modrinth.f");
        assert!(driver.exists(), "driver default semeado");
        assert!(paths.root().join("languages").join("english.json").exists());

        // Edição do usuário é preservada.
        std::fs::write(&driver, "-- editado pelo usuário").expect("edita driver");
        ensure_defaults(&paths).expect("segundo boot é no-op");
        let kept = std::fs::read_to_string(&driver).expect("relê driver");
        assert!(
            kept.contains("editado pelo usuário"),
            "driver intacto: {kept}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rotina_de_boot_migra_idioma_antigo_sem_meta() {
        let root =
            std::env::temp_dir().join(format!("fogueira-boot-migration-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);

        ensure_defaults(&paths).expect("primeiro boot semeia tudo");
        // Instala o formato antigo por cima, com texto do usuário.
        let english = paths.root().join("languages").join("english.json");
        std::fs::write(
            &english,
            r#"{"nav.home":"My Home","status.ready":"Ready."}"#,
        )
        .expect("volta ao formato antigo");

        ensure_defaults(&paths).expect("boot roda a rotina de migração");
        let migrated: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&english).expect("relê english"))
                .expect("JSON válido");
        assert_eq!(migrated["meta"]["id"], "english");
        assert_eq!(migrated["meta"]["default"], true);
        assert_eq!(migrated["nav.home"], "My Home");

        // Idempotente: boot seguinte não mexe mais.
        let before = std::fs::read(&english).expect("bytes migrados");
        ensure_defaults(&paths).expect("terceiro boot");
        assert_eq!(std::fs::read(&english).expect("bytes finais"), before);

        let _ = std::fs::remove_dir_all(&root);
    }
}
