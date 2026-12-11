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
//! Por último, os serviços `root` (`drivers/root/`, categoria `root`)
//! rodam: todo `start_on_boot(ctx)` declarado é chamado sempre no boot
//! (serviço de background — é lá que mora qualquer migração de formato,
//! nunca no núcleo). Ver `drivers::run_routines_boot`.

use crate::error::Result;
use crate::paths::Paths;

/// Garante os defaults (drivers + idiomas) na raiz de dados e chama os
/// `start_on_boot`. Idempotente; nunca sobrescreve arquivos do usuário
/// (roots podem migrar formatos — a regra é deles, em `drivers/root/`).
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
    fn seeds_drivers_and_languages_without_overwriting() {
        let root = std::env::temp_dir().join(format!("fogueira-boot-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);

        ensure_defaults(&paths).expect("semeia defaults");
        let driver = paths.drivers_dir().join("find").join("modrinth.f");
        assert!(driver.exists(), "driver default semeado");
        assert!(
            paths.drivers_dir().join("misc").is_dir(),
            "misc/ semeada (vazia: libs do usuário)"
        );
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
    fn boot_routine_migrates_legacy_language_without_meta() {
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

    #[test]
    fn migrates_uuid_instance_to_named_instances() {
        let root =
            std::env::temp_dir().join(format!("fogueira-boot-instance-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);
        ensure_defaults(&paths).expect("primeiro boot semeia tudo");

        // Layout antigo: users/<dono>/instances/<uuid>/minecraft/...
        let uuid = uuid::Uuid::new_v4();
        let old_dir = paths
            .root()
            .join("users/tester/instances")
            .join(uuid.to_string());
        let game_dir = old_dir.join("minecraft");
        std::fs::create_dir_all(game_dir.join("saves")).expect("cria saves antigo");
        std::fs::write(game_dir.join("saves/world.txt"), "mundo").expect("escreve save");
        std::fs::write(
            old_dir.join("instance.json"),
            format!(
                r#"{{"id":"{uuid}","name":"Minha Instancia","game_version":"1.20.1","loader":{{"kind":""}},"owner":"tester"}}"#
            ),
        )
        .expect("escreve instance antigo");

        ensure_defaults(&paths).expect("boot migra a instância");

        let new_dir = paths.instances().join("minha-instancia");
        assert_eq!(
            std::fs::read_to_string(new_dir.join("saves/world.txt")).expect("save migrado"),
            "mundo"
        );
        let migrated: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(new_dir.join("instance.json")).expect("relê"),
        )
        .expect("JSON válido");
        assert_eq!(migrated["folder"], "minha-instancia");
        assert_eq!(migrated["id"], uuid.to_string());
        assert!(!old_dir.exists(), "layout antigo removido");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn migrates_legacy_root_settings_to_active_user() {
        let root =
            std::env::temp_dir().join(format!("fogueira-boot-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);
        ensure_defaults(&paths).expect("primeiro boot semeia tudo");

        // Legado pré-cadastro + conta ativa já gravada.
        std::fs::write(
            root.join("settings.json"),
            r#"{"language":"english","java_provider":"temurin"}"#,
        )
        .expect("settings legado");
        std::fs::write(
            root.join("accounts.json"),
            r#"{"accounts":[],"active":"alice"}"#,
        )
        .expect("accounts");

        ensure_defaults(&paths).expect("boot migra o legado");

        let own = root.join("users/alice/settings.json");
        assert_eq!(
            std::fs::read_to_string(&own).expect("settings do usuário"),
            r#"{"language":"english","java_provider":"temurin"}"#
        );
        assert!(!root.join("settings.json").exists(), "legado saiu da raiz");

        // Idempotente: boot seguinte não mexe mais.
        ensure_defaults(&paths).expect("segundo boot");
        assert!(own.exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
