use super::seed::ENGLISH_JSON;
use super::*;

#[test]
fn discovers_custom_language_by_meta_and_resolves_alias() {
    let root = std::env::temp_dir().join(format!("fogueira-lang-discovery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    let dir = languages_dir(&paths);
    std::fs::create_dir_all(&dir).expect("cria languages/");
    std::fs::write(
        dir.join("base.json"),
        r#"{"meta":{"id":"base","name":"Base","default":true,"aliases":["base-alias"]},"nav.home":"Home","status.ready":"Ready."}"#,
    )
    .expect("escreve base");
    std::fs::write(
        dir.join("klingon.json"),
        r#"{"meta":{"id":"tlh","name":"tlhIngan","aliases":["klingon"]},"nav.home":"pa'"}"#,
    )
    .expect("escreve custom");

    // Descoberta só pelo meta em disco: nenhum nome é conhecido a priori.
    let available = available_languages(&paths);
    assert_eq!(available.len(), 2);
    assert_eq!(available[0].id(), "base"); // padrão primeiro
    assert!(available[0].is_default());
    let custom = available.iter().find(|l| l.id() == "tlh").expect("custom");
    assert_eq!(custom.display_name(), "tlhIngan");
    assert!(custom.matches_search("klingon"));

    // Resolução por id/alias (sem caixa), desconhecido/vazio -> padrão.
    assert_eq!(resolve_language(&available, "KLINGON").id(), "tlh");
    assert_eq!(resolve_language(&available, "tlh").id(), "tlh");
    assert_eq!(resolve_language(&available, "").id(), "base");
    assert_eq!(resolve_language(&available, "nao-existe").id(), "base");

    // Dicionário do custom sobre a base padrão descoberta.
    let texts = dictionary(&paths, &resolve_language(&available, "tlh"));
    assert_eq!(tr(Text::NavHome, &texts), "pa'");
    assert_eq!(tr(Text::StatusReady, &texts), "Ready.");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn dictionary_cache_picks_up_edited_file() {
    // Cache invalidado por fingerprint (nome+tamanho+mtime): editar
    // o JSON em disco muda a impressão e a próxima leitura relê.
    let root = std::env::temp_dir().join(format!("fogueira-lang-edit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    let dir = languages_dir(&paths);
    std::fs::create_dir_all(&dir).expect("cria languages/");
    std::fs::write(
        dir.join("english.json"),
        r#"{"meta":{"id":"english","name":"English","default":true},"nav.home":"Home"}"#,
    )
    .expect("escreve en");

    let available = available_languages(&paths);
    let en = &available[0];
    assert_eq!(tr(Text::NavHome, &dictionary(&paths, en)), "Home");
    assert_eq!(
        tr_default_at(&paths, Text::NavHome, &[]),
        "Home",
        "hit do cache do padrão"
    );

    // Edição (comprimento diferente garante fingerprint novo):
    // o cache não pode servir o valor antigo.
    std::fs::write(
        dir.join("english.json"),
        r#"{"meta":{"id":"english","name":"English","default":true},"nav.home":"Início editado"}"#,
    )
    .expect("reescreve en");
    assert_eq!(
        tr(Text::NavHome, &dictionary(&paths, en)),
        "Início editado",
        "edição em disco substitui o cache"
    );
    assert_eq!(tr_default_at(&paths, Text::NavHome, &[]), "Início editado");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn key_round_trips() {
    for text in [
        Text::StatusReady,
        Text::NavHome,
        Text::MsgSettingsSaved,
        Text::CoreErrorRequiredField,
        Text::CoreErrorModpackSha1,
        Text::MsgJobLost,
    ] {
        assert_eq!(Text::from_key(text.key()), Some(text));
    }
    assert_eq!(Text::from_key("nao-existe"), None);
}

#[test]
fn err_default_resolves_discovered_default_language() {
    // `err_default`/`tr_default`: o idioma padrão vem do disco
    // (descoberto pelo `meta.default`), nunca da tabela de seed.
    let root =
        std::env::temp_dir().join(format!("fogueira-lang-errdefault-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    let dir = languages_dir(&paths);
    std::fs::create_dir_all(&dir).expect("cria languages/");
    std::fs::write(
        dir.join("klingon.json"),
        r#"{"meta":{"id":"tlh","name":"tlhIngan","default":true,"aliases":[]},"core.error.required_field":"tlh required: {key}"}"#,
    )
    .expect("escreve padrao customizado");
    let message = tr_default_at(
        &paths,
        Text::CoreErrorRequiredField,
        &[("key", "id".to_string())],
    );
    assert_eq!(message, "tlh required: id");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn all_languages_share_the_same_keys_as_en() {
    fn placeholders(value: &str) -> Vec<&str> {
        // Conjunto (a ordem pode variar entre idiomas, ex.: "{total}中{shown}").
        let mut tokens: Vec<&str> = value
            .split('{')
            .skip(1)
            .filter_map(|rest| rest.split('}').next())
            .collect();
        tokens.sort();
        tokens
    }

    // Referência canônica é o JSON descoberto por `meta.default`, nunca um
    // nome de idioma conhecido pelo teste.
    let default_contents = DEFAULT_FILES
        .iter()
        .find_map(|(filename, contents)| {
            let stem = filename.trim_end_matches(".json");
            parse_language(contents, stem, PathBuf::new())
                .is_default()
                .then_some(*contents)
        })
        .expect("exatamente um idioma meta.default");
    let english = parse_strings(default_contents);
    assert!(!english.is_empty());
    // Só empacotamento (igual à tabela de drivers): o núcleo não pode
    // depender do nome destes arquivos — quem manda é o `meta` dentro.
    let mut defaults = 0usize;
    for (filename, contents) in DEFAULT_FILES {
        let stem = filename.trim_end_matches(".json");
        let meta = parse_language(contents, stem, PathBuf::new());
        assert_eq!(meta.id(), stem, "meta.id de {stem}");
        assert!(!meta.display_name().is_empty(), "meta.name de {stem}");
        if meta.is_default() {
            defaults += 1;
        }
        let map = parse_strings(contents);
        assert_eq!(map.len(), english.len(), "{stem}");
        for (key, en_value) in &english {
            let value = map
                .get(key)
                .unwrap_or_else(|| panic!("chave {key} faltando em {stem}"));
            assert!(!value.is_empty(), "valor vazio em {stem} ({key})");
            assert_eq!(
                placeholders(value),
                placeholders(en_value),
                "placeholders de {key} em {stem}"
            );
            assert!(Text::from_key(key).is_some(), "chave sem variante: {key}");
        }
    }
    assert_eq!(defaults, 1, "exatamente um idioma padrão shipped");
}

#[test]
fn force_rewrites_only_defaults_and_boot_keeps_existing() {
    let root = std::env::temp_dir().join(format!("fogueira-lang-force-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    let dir = languages_dir(&paths);

    assert_eq!(
        ensure_language_files(&paths).expect("semeia"),
        DEFAULT_FILES.len()
    );
    std::fs::write(dir.join("english.json"), "editado").expect("edita en");
    std::fs::write(dir.join("custom.json"), "extra").expect("cria extra");

    // Boot não sobrescreve o que já existe.
    assert_eq!(ensure_language_files(&paths).expect("boot"), 0);
    assert_eq!(
        std::fs::read_to_string(dir.join("english.json")).expect("lê en"),
        "editado"
    );

    // Forçar reescreve só os shipped; o extra do usuário fica intacto.
    assert_eq!(
        force_default_languages(&paths).expect("força"),
        DEFAULT_FILES.len()
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("english.json")).expect("lê en"),
        ENGLISH_JSON
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("custom.json")).expect("lê extra"),
        "extra"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn dictionary_converts_json_with_fallback() {
    let root = std::env::temp_dir().join(format!("fogueira-lang-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);
    let dir = languages_dir(&paths);
    std::fs::create_dir_all(&dir).expect("cria languages/");
    std::fs::write(
        dir.join("english.json"),
        r#"{"nav.home":"Home","status.ready":"Ready."}"#,
    )
    .expect("escreve en");
    std::fs::write(
        dir.join("portuguese-brazil.json"),
        r#"{"nav.home":"Início"}"#,
    )
    .expect("escreve pt");

    let available = available_languages(&paths);
    let pt = dictionary(&paths, &resolve_language(&available, "portuguese-brazil"));
    assert_eq!(tr(Text::NavHome, &pt), "Início");
    // faltando no pt, cai para a base (primeiro descoberto, sem meta.default)
    assert_eq!(tr(Text::StatusReady, &pt), "Ready.");
    // chave desconhecida no JSON é ignorada na conversão
    std::fs::write(dir.join("english.json"), r#"{"nav.home":"Home","x.y":"z"}"#)
        .expect("reescreve en");
    let en = dictionary(&paths, &resolve_language(&available, "english"));
    assert_eq!(tr(Text::NavHome, &en), "Home");
    assert_eq!(tr_repl(Text::NavHome, &en, &[]), "Home");

    let _ = std::fs::remove_dir_all(&root);
}
