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

/// Loader de mods associado à instância.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Loader {
    /// Minecraft puro.
    #[default]
    Vanilla,
    /// Fabric, com a versão do loader.
    Fabric { version: String },
    /// Quilt.
    Quilt { version: String },
    /// Forge.
    Forge { version: String },
    /// NeoForge.
    NeoForge { version: String },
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
    pub loader: Loader,
    /// Sobrescreve a memória máxima global, em MiB.
    #[serde(default)]
    pub memory_max_mb: Option<u32>,
    /// Fixa uma versão principal de Java, ignorando a escolha automática.
    #[serde(default)]
    pub java_major_override: Option<u32>,
    /// Dono da instância (conta usuária; escopo por usuário).
    #[serde(default)]
    pub owner: Uuid,
    /// Caminho do executável Java desta instância (sobrescreve o padrão).
    #[serde(default)]
    pub java_path: Option<String>,
}

impl Instance {
    /// Cria uma nova instância vanilla com um id aleatório para o usuário dado.
    pub fn new(name: impl Into<String>, game_version: impl Into<String>, owner: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            game_version: game_version.into(),
            loader: Loader::Vanilla,
            memory_max_mb: None,
            java_major_override: None,
            owner,
            java_path: None,
        }
    }

    /// Pasta raiz da instância (dentro do diretório do usuário dono).
    pub fn dir(&self, paths: &Paths) -> PathBuf {
        paths.user_instances(self.owner).join(self.id.to_string())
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
    pub fn load(paths: &Paths, owner: Uuid, id: Uuid) -> Result<Self> {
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
