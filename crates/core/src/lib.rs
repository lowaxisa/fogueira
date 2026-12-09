//! Núcleo do **Fogueira**, um launcher de Minecraft focado em contas offline.
//!
//! Este crate contém apenas lógica de domínio: nada de GUI. A aplicação gráfica
//! vive em `crates/gui` e consome esta biblioteca. Manter o núcleo independente
//! de UI permite testar o launcher de forma headless (ex.: via CLI futura).
//!
//! Organização (ver `docs/PLAN.md`):
//! - [`accounts`]  — contas offline, UUID, skins/capas.
//! - [`instance`]  — modelo e diretórios de instâncias.
//! - [`settings`]  — preferências globais persistidas.
//! - [`paths`]     — resolução de diretórios de dados.
//! - [`error`]     — tipo de erro unificado.
//! - [`minecraft`] — manifesto, versão e instalação vanilla.
//! - [`sources`]   — fontes via drivers Fogo (Modrinth/CurseForge).
//!
//! Módulos futuros (ainda não criados): `java` (JVM), `loaders`
//! (Fabric/Forge/Quilt/NeoForge) e `content` (mods/texturas/shaders/modpacks).

pub mod accounts;
pub mod error;
pub mod fogo;
pub mod http;
pub mod instance;
pub mod java;
pub mod logging;
pub mod minecraft;
pub mod paths;
pub mod settings;
pub mod sources;

pub use error::{FogueiraError, Result};
pub use paths::Paths;
