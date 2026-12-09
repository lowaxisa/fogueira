//! JVMs gerenciadas: seleção por versão principal, download, extração e flags.

pub mod manager;
pub mod runtime;

pub use manager::{ensure_java, ensure_runtime, flags_for, installed_java};
pub use runtime::{FogoRuntime, RuntimeCandidate};
