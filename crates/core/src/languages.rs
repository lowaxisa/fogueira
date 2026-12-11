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

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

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

const ENGLISH_JSON: &str = include_str!("../assets/languages/english.json");
const PORTUGUESE_BRAZIL_JSON: &str = include_str!("../assets/languages/portuguese-brazil.json");
const SPANISH_JSON: &str = include_str!("../assets/languages/spanish.json");
const GERMAN_JSON: &str = include_str!("../assets/languages/german.json");
const FRENCH_JSON: &str = include_str!("../assets/languages/french.json");
const RUSSIAN_JSON: &str = include_str!("../assets/languages/russian.json");
const JAPANESE_JSON: &str = include_str!("../assets/languages/japanese.json");
const CHINESE_SIMPLIFIED_JSON: &str = include_str!("../assets/languages/chinese-simplified.json");
const ARABIC_JSON: &str = include_str!("../assets/languages/arabic.json");

const DEFAULT_FILES: [(&str, &str); 9] = [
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
mod tests {
    use super::*;

    #[test]
    fn discovers_custom_language_by_meta_and_resolves_alias() {
        let root =
            std::env::temp_dir().join(format!("fogueira-lang-discovery-{}", std::process::id()));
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

        let english = parse_strings(ENGLISH_JSON);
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
}
