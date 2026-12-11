//! Fontes de conteúdo (Modrinth, ...) abstraídas por drivers Fogo.
//!
//! O núcleo só enxerga o trait [`ModSource`] e os tipos normalizados abaixo. Os
//! endpoints concretos vivem nos arquivos `.f` em
//! `crates/core/assets/drivers/find/` (semeados no boot em
//! `<raiz>/drivers/find/`).

pub mod runtime;

pub use runtime::FogoSource;

use crate::error::Result;

/// Tipo de conteúdo gerenciável.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ContentKind {
    /// Mods (`.jar` em `mods/`).
    #[default]
    Mod,
    /// Modpacks.
    Modpack,
    /// Pacotes de textura.
    Resourcepack,
    /// Shaders.
    Shader,
    /// Datapacks.
    Datapack,
}

impl ContentKind {
    /// Todos os tipos normalizados (vocabulário do núcleo; quem declara
    /// quais uma fonte suporta é o `meta.kinds` do driver dela).
    pub const ALL: [Self; 5] = [
        ContentKind::Mod,
        ContentKind::Modpack,
        ContentKind::Resourcepack,
        ContentKind::Shader,
        ContentKind::Datapack,
    ];

    /// Identificador usado nos drivers (`.f`).
    pub fn as_str(self) -> &'static str {
        match self {
            ContentKind::Mod => "mod",
            ContentKind::Modpack => "modpack",
            ContentKind::Resourcepack => "resourcepack",
            ContentKind::Shader => "shader",
            ContentKind::Datapack => "datapack",
        }
    }

    /// Converte o identificador textual do driver.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "mod" => ContentKind::Mod,
            "modpack" => ContentKind::Modpack,
            "resourcepack" => ContentKind::Resourcepack,
            "shader" => ContentKind::Shader,
            "datapack" => ContentKind::Datapack,
            _ => return None,
        })
    }
}

/// Parâmetros de busca normalizados.
#[derive(Debug, Clone)]
pub struct SearchQuery {
    pub text: String,
    pub kind: ContentKind,
    pub game_version: Option<String>,
    pub loader: Option<String>,
    pub sort: Option<String>,
    pub limit: usize,
    pub offset: usize,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            text: String::new(),
            kind: ContentKind::Mod,
            game_version: None,
            loader: None,
            sort: None,
            limit: 20,
            offset: 0,
        }
    }
}

/// Item de resultado de busca.
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: Option<String>,
    pub icon: Option<String>,
    pub downloads: u64,
    pub kind: Option<ContentKind>,
}

/// Resultado paginado de busca.
#[derive(Debug, Clone)]
pub struct SearchResults {
    pub total: u64,
    pub hits: Vec<SearchHit>,
}

/// Arquivo disponível para download.
#[derive(Debug, Clone)]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    pub sha1: Option<String>,
    pub sha512: Option<String>,
    pub size: u64,
    pub primary: bool,
}

/// Dependência declarada por uma versão.
#[derive(Debug, Clone)]
pub struct VersionDependency {
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub kind: Option<String>,
}

/// Versão publicada de um projeto.
#[derive(Debug, Clone)]
pub struct ProjectVersion {
    pub id: String,
    pub name: String,
    /// Número de versão declarado pela fonte (ex.: Modrinth `version_number`).
    pub version_number: Option<String>,
    /// Data de publicação declarada pela fonte (ISO 8601, comparável como texto).
    pub date_published: Option<String>,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub release_type: Option<String>,
    pub dependencies: Vec<VersionDependency>,
    pub files: Vec<VersionFile>,
}

impl ProjectVersion {
    /// Arquivo principal (primário ou primeiro).
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files
            .iter()
            .find(|file| file.primary)
            .or_else(|| self.files.first())
    }
}

/// A versão mais nova da lista, segundo o que a fonte declarou: maior
/// `date_published`, senão maior `version_number` (faixas estilo Maven),
/// senão a primeira (convenção das fontes: lista já vem da mais nova).
pub fn newest_version(versions: &[ProjectVersion]) -> Option<&ProjectVersion> {
    use crate::content::version_range::compare_versions;
    versions.iter().max_by(|a, b| {
        let by_date = a
            .date_published
            .as_deref()
            .unwrap_or_default()
            .cmp(b.date_published.as_deref().unwrap_or_default());
        if by_date != std::cmp::Ordering::Equal
            && (a.date_published.is_some() || b.date_published.is_some())
        {
            return by_date;
        }
        compare_versions(
            a.version_number.as_deref().unwrap_or_default(),
            b.version_number.as_deref().unwrap_or_default(),
        )
    })
}

/// A versão candidata a atualizar o que está instalado (`installed_id`), ou
/// `None` quando já é a mais nova. Identidade manda: se a mais nova tem outro
/// id, há atualização — mesmo que `installed_id` nem esteja na lista (ex.:
/// filtro mudou). Sem proveniência (`None`), a mais nova é a candidata.
pub fn outdated_candidate<'a>(
    installed_id: Option<&str>,
    versions: &'a [ProjectVersion],
) -> Option<&'a ProjectVersion> {
    let newest = newest_version(versions)?;
    if Some(newest.id.as_str()) == installed_id {
        None
    } else {
        Some(newest)
    }
}

/// Projeto (mod, textura, ...) com detalhes e versões.
#[derive(Debug, Clone)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: Option<String>,
    pub icon: Option<String>,
    pub downloads: Option<u64>,
    pub kind: Option<ContentKind>,
    pub versions: Vec<ProjectVersion>,
}

/// Metadados do driver.
#[derive(Debug, Clone)]
pub struct SourceMeta {
    pub id: String,
    pub name: String,
    pub kinds: Vec<ContentKind>,
    pub capabilities: Vec<String>,
}

impl SourceMeta {
    /// Indica se o driver declara uma capacidade (`search`, `hash_lookup`, ...).
    pub fn has_capability(&self, name: &str) -> bool {
        self.capabilities.iter().any(|c| c == name)
    }
}

/// Interface de uma fonte de conteúdo.
pub trait ModSource {
    /// Metadados do driver.
    fn meta(&self) -> &SourceMeta;

    /// Busca projetos.
    fn search(&self, query: &SearchQuery) -> Result<SearchResults>;

    /// Detalhes de um projeto.
    fn project(&self, id: &str) -> Result<Project>;

    /// Versões de um projeto, opcionalmente filtradas.
    fn versions(
        &self,
        id: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
    ) -> Result<Vec<ProjectVersion>>;

    /// Procura a versão de onde partiu um arquivo por SHA-1.
    fn hash_lookup(&self, sha1: &str) -> Result<Option<ProjectVersion>>;

    /// Baixa os bytes de uma versão (opcional por fonte).
    fn download(&self, version: &ProjectVersion) -> Result<Vec<u8>> {
        let _ = version;
        Err(crate::languages::err_default(
            crate::languages::Text::CoreErrorSourceNoDownload,
            &[("id", self.meta().id.clone())],
        ))
    }
}
