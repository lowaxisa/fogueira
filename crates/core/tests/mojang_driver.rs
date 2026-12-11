//! Driver `game` Mojang contra a rede real (ignorado por padrão):
//! `game_plan` nas eras de convenção de argumentos — `arguments`
//! (1.13 → 26.x, com `javaVersion`) e legado `minecraftArguments`
//! (rd → 1.12.2, normalização de placeholders + Java 8 sem
//! `javaVersion`, era 1.6.x). Baixa só manifestos/JSONs de versão
//! (via `game_plan`), nunca jars.
use fogueira_core::drivers::DriverRegistry;
use fogueira_core::http::default_client;
use fogueira_core::minecraft::game::{FogoGame, GamePlan};
use fogueira_core::paths::Paths;

fn check_common(version: &str, plan: &GamePlan) {
    assert_eq!(plan.version_id, version, "{version}");
    let main = plan.main_class.as_deref().unwrap_or("");
    assert!(!main.is_empty(), "{version}: sem mainClass");
    assert!(plan.client.is_some(), "{version}: sem client");
    assert!(!plan.libraries.is_empty(), "{version}: sem libraries");
    assert!(plan.asset_index.is_some(), "{version}: sem assetIndex");
    for arg in &plan.game_args {
        assert!(
            !arg.contains("${auth_session}")
                && !arg.contains("${game_assets}")
                && !arg.contains("${user_properties}"),
            "{version}: placeholder antigo não normalizado: {arg}"
        );
    }
}

#[test]
#[ignore = "rede real: manifestos Mojang via curl (sem baixar jars)"]
fn live_plan_por_era_de_args() {
    let root = std::env::temp_dir().join(format!("fogueira-mojang-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    fogueira_core::boot::ensure_defaults(&paths).expect("semeia defaults");
    let registry = DriverRegistry::load(&paths, default_client()).expect("carrega registro");
    let game = FogoGame::new(registry.first_with_capability("game").expect("driver game"));

    // Era `arguments` (1.13+): jvm args presentes, --username presente.
    for version in [
        "26.4", "1.21.5", "1.20.1", "1.19.4", "1.17.1", "1.16.5", "1.13.2",
    ] {
        let plan = game.plan(version).expect("plano moderno");
        check_common(version, &plan);
        assert!(
            plan.java_major.is_some(),
            "{version}: era arguments tem javaVersion"
        );
        // Args são do init (loader vanilla), não do download.
        let vanilla = fogueira_core::loaders::FogoLoader::new(
            registry.by_id("vanilla").expect("driver vanilla"),
        );
        let init = vanilla.plan(version, version).expect("plano de init");
        assert!(!init.jvm_args.is_empty(), "{version}: sem jvm args");
        assert_eq!(init.java_major, plan.java_major, "{version}: major do init");
        assert!(
            init.game_args.iter().any(|a| a == "--username"),
            "{version}"
        );
    }

    // Era legada (rd → 1.12.2): download sem args; quem emite os args
    // de init (incl. -Djava.library.path) é o loader vanilla. Java 8
    // (explícito ou da era 1.6.x sem javaVersion).
    for version in [
        "1.12.2",
        "1.11.2",
        "1.8.9",
        "1.7.10",
        "1.6.4",
        "1.6.1",
        "13w36a",
        "1.5.2",
        "1.3.2",
        "b1.7.3",
        "a1.2.6",
        "rd-160052",
    ] {
        let plan = game.plan(version).expect("plano legado");
        check_common(version, &plan);
        assert_eq!(plan.java_major, Some(8), "{version}: legado roda em Java 8");
        assert!(
            plan.jvm_args.is_empty() && plan.game_args.is_empty(),
            "{version}: download legado não emite args (é do init)"
        );
        let vanilla = fogueira_core::loaders::FogoLoader::new(
            registry.by_id("vanilla").expect("driver vanilla"),
        );
        let init = vanilla
            .plan(version, version)
            .expect("plano de init legado");
        assert_eq!(init.java_major, Some(8), "{version}: init declara Java 8");
        assert!(
            init.jvm_args
                .iter()
                .any(|a| a == "-Djava.library.path=${natives_directory}"),
            "{version}: init legado sem java.library.path: {:?}",
            init.jvm_args
        );
        assert!(!init.game_args.is_empty(), "{version}: sem game args");
    }

    let _ = std::fs::remove_dir_all(&root);
}
