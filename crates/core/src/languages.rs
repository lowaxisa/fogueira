//! Sistema de linguagem: arquivos JSON em `<raiz>/languages/`.
//!
//! O padrão é **inglês** (`english.json`). Os nomes dos arquivos são os
//! nomes das línguas **em inglês** (`english.json`,
//! `portuguese-brazil.json`, …). Como os drivers, nada vem embutido no
//! runtime: o boot semeia os JSONs default desta versão do executável na
//! pasta `languages/` (só se faltarem) e daí em diante só se lê do disco.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

pub const ENGLISH_JSON: &str = include_str!("../assets/languages/english.json");
pub const PORTUGUESE_BRAZIL_JSON: &str = include_str!("../assets/languages/portuguese-brazil.json");

/// Idioma padrão quando a configuração não casa com nenhum arquivo.
pub const DEFAULT_LANGUAGE: &str = "english";

const DEFAULT_FILES: [(&str, &str); 2] = [
    ("english.json", ENGLISH_JSON),
    ("portuguese-brazil.json", PORTUGUESE_BRAZIL_JSON),
];

pub fn languages_dir(paths: &Paths) -> PathBuf {
    paths.root().join("languages")
}

/// Boot: escreve os JSONs default onde ainda faltarem.
/// Retorna quantos arquivos criou.
pub fn ensure_language_files(paths: &Paths) -> Result<usize> {
    let dir = languages_dir(paths);
    let mut created = 0usize;
    for (filename, contents) in DEFAULT_FILES {
        let dest = dir.join(filename);
        if dest.exists() {
            continue;
        }
        std::fs::create_dir_all(&dir).map_err(|e| FogueiraError::io(&dir, e))?;
        std::fs::write(&dest, contents).map_err(|e| FogueiraError::io(&dest, e))?;
        created += 1;
    }
    Ok(created)
}

/// Normaliza o valor de `settings.language` para o nome do arquivo (sem `.json`).
pub fn normalize_language(name: &str) -> String {
    let lowered = name.trim().to_lowercase().replace('_', "-");
    match lowered.as_str() {
        "" | "english" | "en" | "en-us" | "en-gb" => DEFAULT_LANGUAGE.to_string(),
        "portuguese-brazil" | "portuguese" | "pt" | "pt-br" => "portuguese-brazil".to_string(),
        other => other.to_string(),
    }
}

fn read_language_file(paths: &Paths, stem: &str) -> BTreeMap<String, String> {
    let path = languages_dir(paths).join(format!("{stem}.json"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        return BTreeMap::new();
    };
    serde_json::from_str::<BTreeMap<String, String>>(&text).unwrap_or_default()
}

/// Carrega o dicionário do idioma pedido sobre a base em inglês
/// (chaves faltantes caem para o inglês; sem arquivo, volta vazio).
pub fn load_language(paths: &Paths, setting: &str) -> BTreeMap<String, String> {
    let mut map = read_language_file(paths, DEFAULT_LANGUAGE);
    let wanted = normalize_language(setting);
    if wanted != DEFAULT_LANGUAGE {
        map.extend(read_language_file(paths, &wanted));
    }
    map
}

/// Idiomas disponíveis em disco (nomes-base dos `*.json`, ordenados com o
/// padrão primeiro). Usado pelo seletor de idioma da UI.
pub fn available_languages(paths: &Paths) -> Vec<String> {
    let dir = languages_dir(paths);
    let mut stems: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|ext| ext == "json").unwrap_or(false)
                && let Some(stem) = path
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            {
                stems.push(stem);
            }
        }
    }
    stems.sort();
    if let Some(pos) = stems.iter().position(|stem| stem == DEFAULT_LANGUAGE) {
        let default = stems.remove(pos);
        stems.insert(0, default);
    }
    stems
}

/// Dicionário do idioma configurado em `settings.json` (para mensagens de
/// progresso emitidas pelo núcleo).
pub fn current_dictionary(paths: &Paths) -> BTreeMap<String, String> {
    let settings = crate::settings::Settings::load(paths).unwrap_or_default();
    load_language(paths, &settings.language)
}

/// Traduz `key` no dicionário; sem tradução, devolve a própria chave.
pub fn tr(map: &BTreeMap<String, String>, key: &str) -> String {
    map.get(key).cloned().unwrap_or_else(|| key.to_string())
}

/// Como [`tr`], substituindo `{token}` pelos valores dados.
pub fn tr_repl(map: &BTreeMap<String, String>, key: &str, pairs: &[(&str, String)]) -> String {
    let mut text = tr(map, key);
    for (token, value) in pairs {
        text = text.replace(&format!("{{{token}}}"), value);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza_nomes() {
        assert_eq!(normalize_language(""), "english");
        assert_eq!(normalize_language("en-US"), "english");
        assert_eq!(normalize_language("pt-BR"), "portuguese-brazil");
        assert_eq!(normalize_language("portuguese-brazil"), "portuguese-brazil");
        assert_eq!(normalize_language("Deutsch"), "deutsch");
    }
}
