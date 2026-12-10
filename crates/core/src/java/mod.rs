//! JVMs gerenciadas: seleção por versão principal, download, extração e flags.

pub mod manager;
pub mod runtime;

pub use manager::{ensure_java, ensure_runtime, installed_java, java_flags};
pub use runtime::{FogoRuntime, RuntimeCandidate};
