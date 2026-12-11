//! Semeadura dos idiomas default shipped (tabela de empacotamento
//! + escrita onde faltar). Extraído de `languages.rs`: responsabilidade
//!   única — boot/seed, sem lógica de descoberta/resolução.

use super::languages_dir;
use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

pub(super) const ENGLISH_JSON: &str = include_str!("../../assets/languages/english.json");
pub(super) const PORTUGUESE_BRAZIL_JSON: &str =
    include_str!("../../assets/languages/portuguese-brazil.json");
pub(super) const SPANISH_JSON: &str = include_str!("../../assets/languages/spanish.json");
pub(super) const GERMAN_JSON: &str = include_str!("../../assets/languages/german.json");
pub(super) const FRENCH_JSON: &str = include_str!("../../assets/languages/french.json");
pub(super) const RUSSIAN_JSON: &str = include_str!("../../assets/languages/russian.json");
pub(super) const JAPANESE_JSON: &str = include_str!("../../assets/languages/japanese.json");
pub(super) const CHINESE_SIMPLIFIED_JSON: &str =
    include_str!("../../assets/languages/chinese-simplified.json");
pub(super) const ARABIC_JSON: &str = include_str!("../../assets/languages/arabic.json");

pub(super) const DEFAULT_FILES: [(&str, &str); 9] = [
    ("english.json", ENGLISH_JSON),
    ("portuguese-brazil.json", PORTUGUESE_BRAZIL_JSON),
    ("spanish.json", SPANISH_JSON),
    ("german.json", GERMAN_JSON),
    ("french.json", FRENCH_JSON),
    ("russian.json", RUSSIAN_JSON),
    ("japanese.json", JAPANESE_JSON),
    ("chinese-simplified.json", CHINESE_SIMPLIFIED_JSON),
    ("arabic.json", ARABIC_JSON),
];

/// Boot: escreve os JSONs default onde ainda faltarem (nunca sobrescreve).
/// Retorna quantos arquivos criou.
pub fn ensure_language_files(paths: &Paths) -> Result<usize> {
    write_language_files(paths, false)
}

/// Configurações: **força** a reescrita dos idiomas padrão, sobrescrevendo
/// os JSONs shipped em `<raiz>/languages/`. Arquivos extras do usuário
/// (outros nomes) não são tocados. Retorna quantos reescreveu.
pub fn force_default_languages(paths: &Paths) -> Result<usize> {
    write_language_files(paths, true)
}

fn write_language_files(paths: &Paths, overwrite: bool) -> Result<usize> {
    let dir = languages_dir(paths);
    let mut written = 0usize;
    for (filename, contents) in DEFAULT_FILES {
        let dest = dir.join(filename);
        if dest.exists() && !overwrite {
            continue;
        }
        std::fs::create_dir_all(&dir).map_err(|e| FogueiraError::io(&dir, e))?;
        std::fs::write(&dest, contents).map_err(|e| FogueiraError::io(&dest, e))?;
        written += 1;
    }
    Ok(written)
}
