//! Núcleo do **Fogueira**, um launcher de Minecraft focado em contas offline.
//!
//! Este crate contém apenas lógica de domínio: nada de GUI. A aplicação gráfica
//! vive em `crates/gui` e consome esta biblioteca. Manter o núcleo independente
//! de UI permite testar o launcher de forma headless (ex.: via CLI futura).
//!
//! Organização (ver `docs/PLAN.md` §3.2):
//! - [`accounts`]  — contas offline (UUID de jogador aleatório por conta).
//! - [`instance`]  — modelo e diretórios de instâncias.
//! - [`settings`]  — preferências globais persistidas.
//! - [`paths`]     — resolução de diretórios de dados.
//! - [`boot`]      — semear defaults (drivers, idiomas, configurações).
//! - [`drivers`]   — registro genérico de drivers Fogo (só disco).
//! - [`languages`] — idiomas da UI (`languages/*.json`).
//! - [`logging`]   — log de sessão + espelho contínuo.
//! - [`error`]     — tipo de erro unificado.
//! - [`fogo`]      — sub-linguagem dos drivers (`.f`).
//! - [`http`]      — transporte injetável (curl padrão / reqwest).
//! - [`minecraft`] — instalação vanilla via driver `game` + launch.
//! - [`java`]      — JVM gerenciada via driver `runtime`.
//! - [`loaders`]   — planos de loader via drivers `loader`.
//! - [`sources`]   — fontes via drivers `source` (tipos normalizados).
//! - [`content`]   — mods/texturas/shaders/modpacks instalados.

pub mod accounts;
pub mod boot;
pub mod content;
pub mod drivers;
pub mod error;
pub mod fogo;
pub mod http;
pub mod instance;
pub mod java;
pub mod languages;
pub mod loaders;
pub mod logging;
pub mod minecraft;
pub mod paths;
pub mod settings;
pub mod sources;
pub mod util;

pub use error::{FogueiraError, Result};
pub use paths::Paths;
