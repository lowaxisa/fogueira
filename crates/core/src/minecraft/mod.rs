//! Versões do Minecraft: manifesto, driver `game` (plano de instalação),
//! execução do plano e launch vanilla.

pub mod game;
pub mod install;
pub mod launch;
pub mod manifest;

pub use game::{FogoGame, GamePlan, GameVersion};
pub use install::{
    InstalledVersion, MAX_CACHED_VERSIONS, enforce_version_cache_limit, ensure_natives_installed,
    ensure_version_installed,
};
pub use launch::{LaunchHandle, LaunchSpec, build_launch, spawn};
pub use manifest::{
    LatestVersions, VersionManifest, VersionManifestEntry, fetch_version_manifest,
    filter_version_ids,
};
