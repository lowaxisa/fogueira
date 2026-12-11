//! Núcleo do **Fogueira**, um launcher de Minecraft focado em contas offline.
//!
//! Este crate contém apenas lógica de domínio: nada de GUI. A aplicação gráfica
//! vive em `crates/gui` e consome esta biblioteca. Manter o núcleo independente
//! de UI permite testar o launcher de forma headless (ex.: via CLI futura).
//!
//! Organização (ver `docs/arquitetura/arvore-de-modulos.md`). A fundação compartilhada mora em
//! `fogueira-base` e a linguagem dos drivers em `fogueira-fogo`, reexportadas
//! aqui para os consumidores continuarem usando `fogueira_core::...`:
//! - [`accounts`]  — contas offline (UUID de jogador aleatório por conta).
//! - [`instance`]  — modelo e diretórios de instâncias.
//! - [`settings`]  — preferências globais persistidas.
//! - [`boot`]      — semear defaults (drivers, idiomas).
//! - [`drivers`]   — registro genérico de drivers Fogo (só disco).
//! - [`minecraft`] — instalação vanilla via driver `game` + launch.
//! - [`java`]      — JVM gerenciada via driver `runtime`.
//! - [`loaders`]   — planos de loader via drivers `loader`.
//! - [`sources`]   — fontes via drivers `source` (tipos normalizados).
//! - [`content`]   — mods/texturas/shaders/modpacks instalados.
//! - [`fogo`]      — linguagem dos drivers (`fogueira-fogo`).
//! - [`http`]/[`languages`]/[`logging`]/[`paths`]/[`error`]/[`util`]
//!   — fundação compartilhada (`fogueira-base`).

pub mod accounts;
pub mod boot;
pub mod content;
pub mod drivers;
pub mod instance;
pub mod java;
pub mod languages;
pub mod loaders;
pub mod minecraft;
pub mod settings;
pub mod sources;

pub use fogueira_base::{error, http, logging, paths, util};
pub use fogueira_fogo as fogo;

pub use fogueira_base::{FogueiraError, Paths, Result};
