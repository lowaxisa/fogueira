//! Driver `game` (plano de instalação), execução do plano e launch.

pub mod game;
pub mod install;
pub mod launch;
mod version_args;

pub use game::{FogoGame, GamePlan, GameVersion};
pub use install::{
    InstalledVersion, MAX_CACHED_VERSIONS, enforce_version_cache_limit, ensure_natives_installed,
    ensure_version_installed,
};
pub use launch::{LaunchHandle, LaunchSpec, build_launch, spawn};
