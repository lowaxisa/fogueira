//! Instâncias: cada instância é um *game directory* isolado com seu próprio
//! conjunto de mods, configs e saves, além de um `instance.json` que descreve
//! a versão do Minecraft, o loader e a alocação de memória.
//!
//! Layout em disco (escopado por usuário):
///
/// ```text
/// users/<owner>/
///   instances/<id>/
///     instance.json       metadados e configurações próprias da instância
///     minecraft/          game directory passado para o jogo
///       mods/
///       resourcepacks/
///       shaderpacks/
///       config/
///       saves/
/// ```
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

/// Loader de mods associado à instância, como referência opaca
/// (`kind:version`, ex.: `<driver>:<versão>`).
///
/// O núcleo **não conhece** nenhum loader pelo nome: `kind` é só o `id` do
/// driver correspondente no registro; `vanilla` significa "sem driver".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoaderRef {
    /// Identificador do driver do loader (`vanilla` = nenhum).
    #[serde(default = "default_loader_kind")]
    pub kind: String,
    /// Versão do loader, quando houver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

fn default_loader_kind() -> String {
    "vanilla".to_string()
}

impl Default for LoaderRef {
    fn default() -> Self {
        Self {
            kind: default_loader_kind(),
            version: None,
        }
    }
}

impl LoaderRef {
    pub fn vanilla() -> Self {
        Self::default()
    }

    /// Interpreta texto como `<driver>:<versão>` (vazio ou `vanilla` = sem loader).
    /// Qualquer `kind` é aceito — quem resolve é o registro de drivers.
    pub fn parse(text: &str) -> Option<LoaderRef> {
        let text = text.trim();
        if text.is_empty() {
            return Some(LoaderRef::vanilla());
        }
        match text.split_once(':') {
            Some((kind, version)) => {
                let kind = kind.trim().to_lowercase();
                let version = version.trim();
                if kind.is_empty() || version.is_empty() {
                    return None;
                }
                if kind == "vanilla" {
                    return Some(LoaderRef::vanilla());
                }
                Some(LoaderRef {
                    kind,
                    version: Some(version.to_string()),
                })
            }
            None => {
                let kind = text.to_lowercase();
                if kind == "vanilla" {
                    Some(LoaderRef::vanilla())
                } else {
                    None
                }
            }
        }
    }

    pub fn is_vanilla(&self) -> bool {
        self.kind.eq_ignore_ascii_case("vanilla")
    }

    /// Forma textual `kind:version` (ou só o kind quando vanilla).
    pub fn label(&self) -> String {
        match &self.version {
            Some(version) => format!("{}:{version}", self.kind),
            None => self.kind.clone(),
        }
    }
}

/// Metadados persistentes de uma instância.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instance {
    /// Identificador único (também é o nome da pasta).
    pub id: Uuid,
    /// Nome exibido ao usuário.
    pub name: String,
    /// Versão do Minecraft (ex.: `1.20.1`).
    pub game_version: String,
    /// Loader de mods.
    #[serde(default)]
    pub loader: LoaderRef,
    /// Fixa uma versão principal de Java, ignorando a escolha automática.
    #[serde(default)]
    pub java_major_override: Option<u32>,
    /// Dono da instância: nome literal da conta usuária (`users/<username>/`).
    #[serde(default)]
    pub owner: String,
    /// Caminho do executável Java desta instância (sobrescreve o padrão).
    #[serde(default)]
    pub java_path: Option<String>,
    /// Argumentos extras da JVM **desta instância**, editados pelo usuário
    /// (um por item). São anexados depois dos flags do driver de runtime.
    #[serde(default)]
    pub java_args: Vec<String>,
}

impl Instance {
    /// Cria uma nova instância vanilla com um id aleatório para o usuário dado.
    pub fn new(
        name: impl Into<String>,
        game_version: impl Into<String>,
        owner: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            game_version: game_version.into(),
            loader: LoaderRef::vanilla(),
            java_major_override: None,
            owner: owner.into(),
            java_path: None,
            java_args: Vec::new(),
        }
    }

    /// Pasta raiz da instância (dentro do diretório do usuário dono).
    pub fn dir(&self, paths: &Paths) -> PathBuf {
        paths.user_instances(&self.owner).join(self.id.to_string())
    }

    /// Game directory passado ao jogo.
    pub fn game_dir(&self, paths: &Paths) -> PathBuf {
        self.dir(paths).join("minecraft")
    }

    /// Pasta de mods.
    pub fn mods_dir(&self, paths: &Paths) -> PathBuf {
        self.game_dir(paths).join("mods")
    }

    /// Pasta de resource packs (texturas).
    pub fn resourcepacks_dir(&self, paths: &Paths) -> PathBuf {
        self.game_dir(paths).join("resourcepacks")
    }

    /// Pasta de shaders.
    pub fn shaderpacks_dir(&self, paths: &Paths) -> PathBuf {
        self.game_dir(paths).join("shaderpacks")
    }

    /// Carrega uma instância de um usuário.
    pub fn load(paths: &Paths, owner: &str, id: Uuid) -> Result<Self> {
        let path = paths
            .user_instances(owner)
            .join(id.to_string())
            .join("instance.json");
        let data = fs::read_to_string(&path).map_err(|e| FogueiraError::io(&path, e))?;
        Ok(serde_json::from_str(&data)?)
    }

    /// Grava os metadados da instância, criando suas pastas.
    pub fn save(&self, paths: &Paths) -> Result<()> {
        let dir = self.dir(paths);
        fs::create_dir_all(self.game_dir(paths)).map_err(|e| FogueiraError::io(&dir, e))?;
        let path = dir.join("instance.json");
        let data = serde_json::to_string_pretty(self)?;
        fs::write(&path, data).map_err(|e| FogueiraError::io(&path, e))
    }
}
