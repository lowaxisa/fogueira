//! Instâncias: cada instância é um *game directory* isolado com seu próprio
//! conjunto de mods, configs e saves, além de um `instance.json` que descreve
//! nome, versão do jogo, loader, `java_args` editáveis pelo usuário e dono.
//!
//! Layout em disco (pasta da instância **já é** o game dir):
//!
//! ```text
//! instances/<nome-da-instância>/
//!   instance.json       metadados e configurações próprias da instância
//!   mods/
//!   resourcepacks/
//!   shaderpacks/
//!   config/
//!   saves/
//! ```
//!
//! O nome da pasta vem do nome da instância (slug; campo `folder` persistido
//! p/ não mudar ao renomear o arquivo à mão). Instância **não tem UUID** —
//! UUID é só da conta do Minecraft; a identidade da instância é a pasta.
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

/// Loader associado à instância, como referência opaca
/// (`kind:version`, ex.: `<driver>:<versão>`).
///
/// O núcleo **não conhece** nenhum loader pelo nome: `kind` é só o `id` do
/// driver correspondente no registro; vazio = "sem escolha" (vale o loader
/// marcado `default = true` no meta, ex.: o init vanilla).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoaderRef {
    /// Identificador do driver do loader (vazio = padrão do registro).
    #[serde(default)]
    pub kind: String,
    /// Versão do loader, quando houver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl LoaderRef {
    pub fn unspecified() -> Self {
        Self::default()
    }

    /// Interpreta texto como `<driver>:<versão>` (vazio = sem escolha;
    /// token solto = kind sem versão). Qualquer `kind` é aceito — quem
    /// resolve é o registro de drivers.
    pub fn parse(text: &str) -> Option<LoaderRef> {
        let text = text.trim();
        if text.is_empty() {
            return Some(LoaderRef::unspecified());
        }
        match text.split_once(':') {
            Some((kind, version)) => {
                let kind = kind.trim().to_lowercase();
                let version = version.trim();
                if kind.is_empty() || version.is_empty() {
                    return None;
                }
                Some(LoaderRef {
                    kind,
                    version: Some(version.to_string()),
                })
            }
            None => Some(LoaderRef {
                kind: text.to_lowercase(),
                version: None,
            }),
        }
    }

    /// Sem escolha explícita: vale o loader `default = true` do registro.
    pub fn is_default(&self) -> bool {
        self.kind.is_empty()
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
    /// Nome exibido ao usuário.
    pub name: String,
    /// Nome da pasta em `instances/` (slug do nome ao criar; persistido
    /// p/ a pasta não mudar se o `instance.json` for editado à mão).
    /// Vazio = derivar do nome (`folder_name`).
    #[serde(default)]
    pub folder: String,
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
    /// Slug de nome de instância p/ nome de pasta: minúsculas, cada
    /// caractere não-alfanumérico vira `-`, colapsa e apara `-`.
    /// Vazio/sem letras vira `"instance"`.
    pub fn folder_slug(name: &str) -> String {
        let mut slug = String::new();
        for c in name.chars() {
            if c.is_alphanumeric() {
                slug.extend(c.to_lowercase());
            } else if !slug.ends_with('-') {
                slug.push('-');
            }
        }
        let slug = slug.trim_matches('-');
        if slug.is_empty() {
            "instance".to_string()
        } else {
            slug.to_string()
        }
    }

    /// Nome da pasta efetivo: o persistido (`folder`) ou o slug do nome.
    pub fn folder_name(&self) -> String {
        if self.folder.is_empty() {
            Self::folder_slug(&self.name)
        } else {
            self.folder.clone()
        }
    }

    /// A pasta `slug` em `instances/` já pertence a outra instância
    /// (qualquer pasta existente que não seja `exclude_folder`)?
    /// Nome repetido avisa na hora — nada de sufixo embutido.
    pub fn folder_conflict(paths: &Paths, slug: &str, exclude_folder: &str) -> bool {
        slug != exclude_folder && paths.instances().join(slug).exists()
    }

    /// Cria uma nova instância vanilla para o usuário dado.
    pub fn new(
        name: impl Into<String>,
        game_version: impl Into<String>,
        owner: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            folder: String::new(),
            game_version: game_version.into(),
            loader: LoaderRef::unspecified(),
            java_major_override: None,
            owner: owner.into(),
            java_path: None,
            java_args: Vec::new(),
        }
    }

    /// Pasta raiz da instância — `<raiz>/instances/<nome>/`.
    pub fn dir(&self, paths: &Paths) -> PathBuf {
        paths.instances().join(self.folder_name())
    }

    /// Game directory passado ao jogo: a própria pasta da instância.
    pub fn game_dir(&self, paths: &Paths) -> PathBuf {
        self.dir(paths)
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

    /// Carrega uma instância pelo seu `instance.json` numa pasta dada.
    pub fn load_dir(dir: &std::path::Path) -> Option<Self> {
        let path = dir.join("instance.json");
        let data = fs::read_to_string(path).ok()?;
        serde_json::from_str(&data).ok()
    }

    /// Grava os metadados da instância, criando suas pastas. Na primeira
    /// gravação fixa a pasta pelo slug do nome; nome já usado por outra
    /// instância é erro (`msg.instance_name_taken`) — nada de sufixo.
    pub fn save(&mut self, paths: &Paths) -> Result<()> {
        if self.folder.is_empty() {
            let slug = Self::folder_slug(&self.name);
            if Self::folder_conflict(paths, &slug, "") {
                return Err(crate::languages::err_default(
                    crate::languages::Text::MsgInstanceNameTaken,
                    &[],
                ));
            }
            self.folder = slug;
        }
        let dir = self.dir(paths);
        fs::create_dir_all(self.game_dir(paths)).map_err(|e| FogueiraError::io(&dir, e))?;
        let path = dir.join("instance.json");
        let data = serde_json::to_string_pretty(self)?;
        fs::write(&path, data).map_err(|e| FogueiraError::io(&path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(suffix: &str) -> Paths {
        let root = std::env::temp_dir().join(format!(
            "fogueira-instance-test-{}-{suffix}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        Paths::with_root(root)
    }

    #[test]
    fn folder_is_name_without_uuid_direct_game_dir() {
        let paths = temp_paths("layout");
        let mut instance = Instance::new("Minha Instância!", "1.20.1", "tester");
        instance.save(&paths).expect("salva");
        assert_eq!(instance.folder, "minha-instância");
        assert_eq!(
            instance.dir(&paths),
            paths.instances().join("minha-instância")
        );
        assert_eq!(instance.game_dir(&paths), instance.dir(&paths));
        assert!(instance.dir(&paths).join("instance.json").exists());

        let loaded = Instance::load_dir(&instance.dir(&paths)).expect("carrega da pasta");
        assert_eq!(loaded.name, "Minha Instância!");

        let _ = fs::remove_dir_all(paths.root());
    }

    #[test]
    fn name_collision_errors_without_suffix() {
        let paths = temp_paths("colisao");
        let mut a = Instance::new("Teste", "1.20.1", "tester");
        a.save(&paths).expect("salva a");
        let mut b = Instance::new("Teste", "1.20.1", "tester");
        assert!(b.save(&paths).is_err(), "segunda com mesmo nome não grava");
        assert!(b.folder.is_empty(), "nada de sufixo embutido");
        // A original continua dona da pasta.
        let loaded = Instance::load_dir(&a.dir(&paths)).expect("a continua lá");
        assert_eq!(loaded.folder, "teste");

        let _ = fs::remove_dir_all(paths.root());
    }
}
