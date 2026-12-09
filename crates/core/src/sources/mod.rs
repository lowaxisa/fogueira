//! Fontes de conteúdo (Modrinth, CurseForge, ...) abstraídas por drivers Fogo.
//!
//! O núcleo só enxerga o trait [`ModSource`] e os tipos normalizados abaixo. Os
//! endpoints concretos vivem nos arquivos `.f` embutidos em
//! `crates/core/assets/sources`.

pub mod runtime;

pub use runtime::FogoSource;

use crate::error::{FogueiraError, Result};

/// Driver Modrinth embutido.
pub const MODRINTH_DRIVER: &str = include_str!("../../assets/sources/modrinth.f");
/// Driver CurseForge (ecossistema Forge) embutido.
pub const CURSEFORGE_DRIVER: &str = include_str!("../../assets/sources/curseforge.f");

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

    /// Subpasta dentro da instância onde o conteúdo é instalado.
    pub fn asset_dir(self) -> &'static str {
        match self {
            ContentKind::Mod => "mods",
            ContentKind::Modpack => "modpacks",
            ContentKind::Resourcepack => "resourcepacks",
            ContentKind::Shader => "shaderpacks",
            ContentKind::Datapack => "datapacks",
        }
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
    pub api: u32,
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
        Err(FogueiraError::msg(format!(
            "fonte '{}' ainda não implementa download",
            self.meta().id
        )))
    }
}
