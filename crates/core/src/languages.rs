//! Textos da aplicação por idioma, tipados como enum sobre os JSONs.
//!
//! A **base são os arquivos** `languages/*.json` (semeados no boot a
//! partir de `assets/languages/`). O núcleo lê esses arquivos e os
//! converte para um mapa `HashMap<Text, String>`: cada variante de
//! [`Text`] (nome em inglês descrevendo onde o texto aparece) guarda
//! a chave do JSON, e a string vem do arquivo do idioma.
//!
//! **O núcleo não conhece nenhum idioma pelo nome** (igual aos drivers):
//! cada JSON declara o seu `meta` (`id`, `name`, `default`, `aliases`) e
//! os idiomas disponíveis são descobertos varrendo `languages/` em disco
//! ([`available_languages`]). Adicionar/mudar um idioma = soltar/editar
//! um JSON em `languages/` e rodar o exe de novo — nada recompila.
//!
//! Para adicionar um texto: nova variante + entrada em todos os JSONs
//! de `assets/languages/` (o teste de paridade cobra as mesmas chaves).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::SystemTime;

use crate::error::FogueiraError;
use crate::paths::Paths;

mod seed;

use seed::DEFAULT_FILES;
pub use seed::{ensure_language_files, force_default_languages};

/// Um idioma disponível, **descoberto do disco**: os dados vêm do bloco
/// `meta` do JSON (`id`, nome de exibição, `default`, `aliases`) — o
/// núcleo não tem variantes nem nomes de idioma embutidos. O `id` é o
/// valor persistido em `settings.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    id: String,
    name: String,
    is_default: bool,
    aliases: Vec<String>,
    path: PathBuf,
}

impl Language {
    /// Id do idioma (do `meta.id` do JSON, ou do nome do arquivo).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Nome de exibição (do `meta.name`; sem meta, o próprio id).
    pub fn display_name(&self) -> &str {
        &self.name
    }

    /// Este é o idioma padrão (base de fallback: `meta.default`).
    pub fn is_default(&self) -> bool {
        self.is_default
    }

    /// O idioma contém o texto de busca (nome, id ou alias), sem caixa.
    pub fn matches_search(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty()
            || self.name.to_lowercase().contains(&q)
            || self.id.to_lowercase().contains(&q)
            || self
                .aliases
                .iter()
                .any(|alias| alias.to_lowercase().contains(&q))
    }
}

fn normalize_id(value: &str) -> String {
    value.trim().to_lowercase().replace('_', "-")
}

/// Lê o `meta` de um JSON de idioma (id/nome/default/aliases). Sem meta
/// válido, o id cai para `fallback_id` (o stem do arquivo) — arquivos
/// antigos do usuário continuam descobertos.
fn parse_language(contents: &str, fallback_id: &str, path: PathBuf) -> Language {
    let empty = |id: &str| Language {
        id: id.to_string(),
        name: id.to_string(),
        is_default: false,
        aliases: Vec::new(),
        path: path.clone(),
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(contents) else {
        return empty(fallback_id);
    };
    let Some(meta) = value.get("meta") else {
        return empty(fallback_id);
    };
    let text = |key: &str| {
        meta.get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let id = text("id").unwrap_or(fallback_id).to_string();
    let name = text("name").unwrap_or(&id).to_string();
    let is_default = meta
        .get("default")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let aliases = meta
        .get("aliases")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Language {
        id,
        name,
        is_default,
        aliases,
        path,
    }
}

/// Textos de um JSON de idioma (tudo exceto o bloco `meta`).
fn parse_strings(contents: &str) -> BTreeMap<String, String> {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(contents)
    else {
        return BTreeMap::new();
    };
    map.into_iter()
        .filter(|(key, _)| key != "meta")
        .filter_map(|(key, value)| value.as_str().map(|s| (key, s.to_string())))
        .collect()
}

fn read_strings(path: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(path)
        .map_or_else(|_| BTreeMap::new(), |contents| parse_strings(&contents))
}

/// Impressão digital de `languages/*.json`: (nome, tamanho, mtime)
/// ordenada — obtida **só de metadados** (`read_dir`), sem ler nem
/// parsear arquivo nenhum. É a chave de invalidação dos caches abaixo:
/// editar, criar, apagar ou forçar a reescrita de um JSON muda a
/// impressão e o próximo acesso relê do disco.
type LanguagesFingerprint = Vec<(String, u64, Option<SystemTime>)>;

fn languages_fingerprint(dir: &Path) -> LanguagesFingerprint {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        items.push((
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            meta.len(),
            meta.modified().ok(),
        ));
    }
    items.sort();
    items
}

/// Cache de dicionários por (raiz, idioma). Raízes distintas (testes com
/// raiz temporária) nunca se misturam; o fingerprint decide o acerto.
type DictionaryCacheKey = (PathBuf, String, PathBuf);

static DICTIONARY_CACHE: LazyLock<
    Mutex<HashMap<DictionaryCacheKey, (LanguagesFingerprint, HashMap<Text, String>)>>,
> = LazyLock::new(|| Mutex::new(HashMap::new()));

static AVAILABLE_CACHE: LazyLock<Mutex<HashMap<PathBuf, (LanguagesFingerprint, Vec<Language>)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn dictionary_cache_get(
    key: &DictionaryCacheKey,
    fingerprint: &LanguagesFingerprint,
) -> Option<HashMap<Text, String>> {
    let cache = DICTIONARY_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache
        .get(key)
        .filter(|(cached, _)| cached == fingerprint)
        .map(|(_, texts)| texts.clone())
}

fn dictionary_cache_put(
    key: DictionaryCacheKey,
    fingerprint: LanguagesFingerprint,
    texts: HashMap<Text, String>,
) {
    let mut cache = DICTIONARY_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.insert(key, (fingerprint, texts));
}

/// Descobre os idiomas em `<raiz>/languages/*.json`, lendo o `meta` de
/// cada arquivo (id duplicado: o arquivo posterior na ordem do nome
/// sobrescreve, como no registro de drivers). Ordem: o padrão
/// (`meta.default`) primeiro, depois por nome de exibição.
pub fn available_languages(paths: &Paths) -> Vec<Language> {
    let dir = languages_dir(paths);
    let fingerprint = languages_fingerprint(&dir);
    let root = paths.root().to_path_buf();
    {
        let cache = AVAILABLE_CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((cached, langs)) = cache.get(&root)
            && *cached == fingerprint
        {
            return langs.clone();
        }
    }
    let langs = available_languages_uncached(paths);
    let mut cache = AVAILABLE_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.insert(root, (fingerprint, langs.clone()));
    langs
}

fn available_languages_uncached(paths: &Paths) -> Vec<Language> {
    let dir = languages_dir(paths);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        })
        .collect();
    files.sort();

    let mut by_id: BTreeMap<String, Language> = BTreeMap::new();
    for path in files {
        let Ok(contents) = std::fs::read_to_string(&path) else {
            continue;
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let lang = parse_language(&contents, &stem, path);
        by_id.insert(normalize_id(&lang.id), lang);
    }

    let mut langs: Vec<Language> = by_id.into_values().collect();
    langs.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    langs
}

/// Resolve o id pedido (de `settings.json`) contra os idiomas descobertos:
/// casa por id ou alias do `meta` (sem caixa, `_`/`-` equivalentes);
/// desconhecido/vazio cai para o idioma padrão descoberto.
pub fn resolve_language(available: &[Language], wanted: &str) -> Language {
    let norm = normalize_id(wanted);
    if !norm.is_empty()
        && let Some(found) = available.iter().find(|lang| {
            normalize_id(&lang.id) == norm
                || lang.aliases.iter().any(|alias| normalize_id(alias) == norm)
        })
    {
        return found.clone();
    }
    if let Some(found) = available.iter().find(|lang| lang.is_default) {
        return found.clone();
    }
    if let Some(found) = available.first() {
        return found.clone();
    }
    Language {
        id: norm.clone(),
        name: norm,
        is_default: false,
        aliases: Vec::new(),
        path: PathBuf::new(),
    }
}

/// Idioma configurado **do usuário ativo** (padrão: o descoberto com
/// `meta.default`). As configurações são por usuário: sem conta ativa,
/// vale o legado da raiz.
pub fn current_language(paths: &Paths) -> Language {
    let owner = crate::accounts::AccountStore::load(paths)
        .ok()
        .and_then(|store| store.active);
    let settings = crate::settings::Settings::load_for(paths, owner.as_deref()).unwrap_or_default();
    resolve_language(&available_languages(paths), &settings.language)
}

pub fn languages_dir(paths: &Paths) -> PathBuf {
    paths.root().join("languages")
}

/// Lê os JSONs do disco e converte para o mapa tipado `Text -> String`
/// do idioma pedido (sobre a base do idioma padrão descoberto —
/// `meta.default`: chave faltando no idioma cai para a base).
pub fn dictionary(paths: &Paths, lang: &Language) -> HashMap<Text, String> {
    let fingerprint = languages_fingerprint(&languages_dir(paths));
    let key = (
        paths.root().to_path_buf(),
        normalize_id(&lang.id),
        lang.path.clone(),
    );
    if let Some(hit) = dictionary_cache_get(&key, &fingerprint) {
        return hit;
    }
    let texts = dictionary_uncached(paths, lang);
    dictionary_cache_put(key, fingerprint, texts.clone());
    texts
}

fn dictionary_uncached(paths: &Paths, lang: &Language) -> HashMap<Text, String> {
    let available = available_languages(paths);
    let base = available
        .iter()
        .find(|l| l.is_default)
        .or_else(|| available.first());
    let mut strings = base.map_or_else(BTreeMap::new, |l| read_strings(&l.path));

    let target = available
        .iter()
        .find(|l| normalize_id(&l.id) == normalize_id(&lang.id))
        .map(|l| l.path.clone())
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| {
            if lang.path.as_os_str().is_empty() {
                languages_dir(paths).join(format!("{}.json", lang.id()))
            } else {
                lang.path.clone()
            }
        });
    strings.extend(read_strings(&target));

    strings
        .into_iter()
        .filter_map(|(key, value)| Text::from_key(&key).map(|text| (text, value)))
        .collect()
}

/// Texto de `text` no mapa do idioma; sem tradução, devolve a chave.
pub fn tr(text: Text, texts: &HashMap<Text, String>) -> &str {
    texts
        .get(&text)
        .map(String::as_str)
        .unwrap_or_else(|| text.key())
}

/// Como [`tr`], substituindo `{token}` pelos valores dados.
pub fn tr_repl(text: Text, texts: &HashMap<Text, String>, pairs: &[(&str, String)]) -> String {
    let mut out = tr(text, texts).to_string();
    for (token, value) in pairs {
        out = out.replace(&format!("{{{token}}}"), value);
    }
    out
}

/// Erro do núcleo já localizado no idioma configurado (`settings.json`).
/// Usar onde o chamador já tem `paths` — substitui `FogueiraError::msg(format!(...))`
/// com texto hardcoded.
pub fn err(paths: &Paths, text: Text, pairs: &[(&str, String)]) -> FogueiraError {
    let lang = current_language(paths);
    FogueiraError::msg(tr_repl(text, &dictionary(paths, &lang), pairs))
}

/// Textos do JSON embutido marcado `meta.default` (seleção estrita
/// pelo meta, nunca pela posição na tabela de seed).
///
/// Exceção consciente à regra "nada embutido no runtime": estes textos
/// servem **só como fallback** quando a resolução em disco via
/// `tr_default` falha porque os caminhos não são resolvíveis. A seleção
/// é estritamente por `meta.default`, nunca por nome de idioma; o fluxo
/// normal é o dos JSONs semeados em disco no boot (como em `boot.rs`).
fn embedded_default_texts() -> HashMap<Text, String> {
    static EMBEDDED: OnceLock<HashMap<Text, String>> = OnceLock::new();
    EMBEDDED
        .get_or_init(|| {
            let contents = DEFAULT_FILES
                .iter()
                .find(|(_, contents)| parse_language(contents, "", PathBuf::new()).is_default)
                .map(|(_, contents)| *contents)
                .unwrap_or("");
            parse_strings(contents)
                .into_iter()
                .filter_map(|(key, value)| Text::from_key(&key).map(|found| (found, value)))
                .collect()
        })
        .clone()
}

/// Dicionário do idioma padrão **descoberto em disco**
/// (`meta.default` em `<raiz>/languages/`). Sem idioma padrão em
/// disco, vale o embutido selecionado pelo meta.
fn dictionary_default_at(paths: &Paths) -> HashMap<Text, String> {
    // Acerto de cache **antes** de qualquer `available_languages`:
    // o fingerprint (só metadados) valida a entrada sem parsear nada.
    let fingerprint = languages_fingerprint(&languages_dir(paths));
    let key = (
        paths.root().to_path_buf(),
        "\u{0}default".to_string(),
        PathBuf::new(),
    );
    if let Some(hit) = dictionary_cache_get(&key, &fingerprint) {
        return hit;
    }
    let available = available_languages(paths);
    let texts = match available.iter().find(|lang| lang.is_default) {
        Some(default) => dictionary(paths, default),
        None => embedded_default_texts(),
    };
    dictionary_cache_put(key, fingerprint, texts.clone());
    texts
}

/// Texto de `text` no idioma padrão descoberto em `paths`, com os
/// pares `{token}` substituídos.
pub fn tr_default_at(paths: &Paths, text: Text, pairs: &[(&str, String)]) -> String {
    tr_repl(text, &dictionary_default_at(paths), pairs)
}

/// Como [`tr_default_at`], resolvendo a raiz pela regra padrão:
/// sem raiz resolvível, vale o embutido selecionado pelo meta.
pub fn tr_default(text: Text, pairs: &[(&str, String)]) -> String {
    match Paths::resolve() {
        Ok(paths) => tr_default_at(&paths, text, pairs),
        Err(_) => tr_repl(text, &embedded_default_texts(), pairs),
    }
}

/// Erro localizado sem `Paths` disponível (helpers puros, ex.: validação
/// de conta): idioma padrão descoberto em disco (ver [`tr_default_at`]).
pub fn err_default(text: Text, pairs: &[(&str, String)]) -> FogueiraError {
    FogueiraError::msg(tr_default(text, pairs))
}

pub mod text;
pub mod text_from;
pub mod text_key;

pub use text::Text;

#[cfg(test)]
mod tests;
