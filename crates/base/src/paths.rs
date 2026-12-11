//! Resolução dos diretórios de dados do Fogueira.
//!
//! Tudo que o launcher baixa ou persiste fica sob um único diretório raiz
//! (por padrão o diretório de dados do usuário fornecido por [`directories`]).
//! É possível sobrescrever a raiz com a variável de ambiente `FOGUEIRA_HOME`,
//! o que é útil para testes e para portabilidade.

use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::error::{FogueiraError, Result};

/// Layout de diretórios usado por todo o launcher.
///
/// A estrutura é compartilhada entre instâncias para evitar baixar assets,
/// bibliotecas e JVMs repetidamente:
///
/// ```text
/// <root>/
///   accounts.json        contas offline
///   users/<username>/    contas (escopo por usuário, nome literal)
///     settings.json      preferências **do usuário** (não vazam entre contas)
///   instances/<nome>/    instância (game dir isolado + instance.json; pasta global, filtrada pelo dono)
///   drivers/             drivers Fogo (.f) semeados no boot
///     {find,load,root,misc}/
///   cache/               downloads temporários / metadados HTTP
///   java/<major>/        JVMs baixadas por versão principal
///   libraries/           bibliotecas Java deduplicadas (layout Maven)
///   assets/              objetos e índices de assets
///   versions/            client jars e JSONs de versão
///   logs/                logs do launcher
/// ```
#[derive(Debug, Clone)]
pub struct Paths {
    root: PathBuf,
}

/// `VAR=1` liga; ausente, vazia, `0`, `false` ou `no` desliga
/// (mesma leitura do bootstrap portátil na GUI).
fn env_flag(name: &str) -> bool {
    match std::env::var(name) {
        Ok(value) => {
            let value = value.trim().to_ascii_lowercase();
            !value.is_empty() && value != "0" && value != "false" && value != "no"
        }
        Err(_) => false,
    }
}

/// Raiz explícita de `FOGUEIRA_HOME` (vazia conta como ausente).
fn home_env() -> Option<PathBuf> {
    std::env::var_os("FOGUEIRA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

impl Paths {
    /// Resolve o diretório raiz padrão, respeitando `FOGUEIRA_HOME`.
    ///
    /// Se o executável estiver dentro de uma pasta chamada `fogueira`
    /// (modo portátil, exe único), a raiz é essa pasta — exceto com
    /// `FOGUEIRA_NO_PORTABLE=1` (modo dev), que cai no diretório de
    /// dados do sistema.
    pub fn resolve() -> Result<Self> {
        if let Some(home) = home_env() {
            // Caminho relativo resolvido contra o cwd de quem abriu: o
            // processo do jogo muda de cwd, então a raiz precisa ser
            // absoluta para classpath/natives não apontarem errado.
            let root = std::path::absolute(&home).unwrap_or(home);
            return Ok(Self { root });
        }

        if !env_flag("FOGUEIRA_NO_PORTABLE")
            && let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
            && dir
                .file_name()
                .map(|name| name.eq_ignore_ascii_case("fogueira"))
                .unwrap_or(false)
        {
            return Ok(Self {
                root: dir.to_path_buf(),
            });
        }

        let dirs =
            ProjectDirs::from("com", "fogueira", "Fogueira").ok_or(FogueiraError::HomeNotFound)?;
        Ok(Self {
            root: dirs.data_dir().to_path_buf(),
        })
    }

    /// Cria um layout a partir de uma raiz explícita (testes/tools).
    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Raiz do layout.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Garante que a raiz exista em disco.
    pub fn ensure_root(&self) -> Result<()> {
        std::fs::create_dir_all(&self.root).map_err(|e| FogueiraError::io(&self.root, e))
    }

    /// Diretório das instâncias (`<raiz>/instances/<nome>/`, game dir direto).
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }

    /// Diretório dos usuários (escopo por conta).
    pub fn users(&self) -> PathBuf {
        self.root.join("users")
    }

    /// Diretório de um usuário específico — pelo **nome literal** da conta
    /// (`users/<username>/`): é legível, portátil e o que o usuário vê no
    /// disco. O UUID fica só para o jogo/autenticação (ex.: servidor offline).
    pub fn user_dir(&self, user: &str) -> PathBuf {
        self.users().join(user)
    }

    /// Diretório de instâncias de um usuário.
    pub fn user_instances(&self, user: &str) -> PathBuf {
        self.user_dir(user).join("instances")
    }

    /// Diretório de cache (downloads temporários, metadados).
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }

    /// Diretório das JVMs baixadas.
    pub fn java(&self) -> PathBuf {
        self.root.join("java")
    }

    /// Diretório de bibliotecas Maven deduplicadas.
    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }

    /// Diretório de assets.
    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }

    /// Diretório de versões (client jars + JSONs).
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    /// Diretório de logs.
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// Diretório de drivers Fogo (`drivers/{find,load,root,misc}/`).
    pub fn drivers_dir(&self) -> PathBuf {
        self.root.join("drivers")
    }

    /// Arquivo de preferências **do usuário** (`users/<username>/settings.json`).
    /// Sem conta ativa (`owner = None`, estado pré-cadastro), lê/grava o
    /// legado `<root>/settings.json` — usado só até a primeira conta existir
    /// (aí a rotina `root/boot.f` o migra para o usuário ativo e o remove
    /// da raiz; nunca o núcleo).
    pub fn settings_file_for(&self, owner: Option<&str>) -> PathBuf {
        match owner {
            Some(owner) => self.user_dir(owner).join("settings.json"),
            None => self.root.join("settings.json"),
        }
    }

    /// Arquivo de contas.
    pub fn accounts_file(&self) -> PathBuf {
        self.root.join("accounts.json")
    }
}
