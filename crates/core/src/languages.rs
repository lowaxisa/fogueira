//! Extensão de domínio sobre os idiomas: o que depende de conta ativa e
//! `settings.json` fica no core; descoberta, paridade, dicionário e `Text`
//! vêm de `fogueira-base`.

pub use fogueira_base::languages::*;

use fogueira_base::error::FogueiraError;
use fogueira_base::paths::Paths;

use crate::accounts::AccountStore;
use crate::settings::Settings;

/// Idioma configurado **do usuário ativo** (padrão: o descoberto com
/// `meta.default`). As configurações são por usuário: sem conta ativa,
/// vale o legado da raiz.
pub fn current_language(paths: &Paths) -> fogueira_base::languages::Language {
    let owner = AccountStore::load(paths)
        .ok()
        .and_then(|store| store.active);
    let settings = Settings::load_for(paths, owner.as_deref()).unwrap_or_default();
    fogueira_base::languages::resolve_language(
        &fogueira_base::languages::available_languages(paths),
        &settings.language,
    )
}

/// Erro do núcleo já localizado no idioma configurado (`settings.json`).
/// Usar onde o chamador já tem `paths` — substitui `FogueiraError::msg(format!(...))`
/// com texto hardcoded.
pub fn err(
    paths: &Paths,
    text: fogueira_base::languages::Text,
    pairs: &[(&str, String)],
) -> FogueiraError {
    let lang = current_language(paths);
    FogueiraError::msg(fogueira_base::languages::tr_repl(
        text,
        &fogueira_base::languages::dictionary(paths, &lang),
        pairs,
    ))
}
