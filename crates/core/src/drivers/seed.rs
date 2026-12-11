//! Semeadura dos drivers default shipped (tabela de empacotamento
//! + escrita dos arquivos padrão onde faltarem). Extraído de
//!   `drivers.rs`: responsabilidade única — boot/seed, sem lógica.

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

/// Arquivos default desta versão do executável: `(subpasta, arquivo, conteúdo)`.
/// Usados **só** pelo boot para semear a pasta `drivers/` da raiz de dados; o
/// runtime nunca os lê como embutidos e nenhuma lógica ramifica por estes
/// nomes — são apenas caminhos de empacotamento dos arquivos `.f` shipped.
const DEFAULT_FILES: &[(&str, &str, &str)] = &[
    (
        "find",
        "modrinth.f",
        include_str!("../../assets/drivers/find/modrinth.f"),
    ),
    (
        "find",
        "mojang.f",
        include_str!("../../assets/drivers/find/mojang.f"),
    ),
    (
        "find",
        "temurin.f",
        include_str!("../../assets/drivers/find/temurin.f"),
    ),
    (
        "load",
        "vanilla.f",
        include_str!("../../assets/drivers/load/vanilla.f"),
    ),
    (
        "load",
        "fabric.f",
        include_str!("../../assets/drivers/load/fabric.f"),
    ),
    (
        "load",
        "quilt.f",
        include_str!("../../assets/drivers/load/quilt.f"),
    ),
    (
        "load",
        "forge.f",
        include_str!("../../assets/drivers/load/forge.f"),
    ),
    (
        "load",
        "neoforge.f",
        include_str!("../../assets/drivers/load/neoforge.f"),
    ),
    (
        "load",
        "generic_runner.f",
        include_str!("../../assets/drivers/load/generic_runner.f"),
    ),
    (
        "root",
        "boot.f",
        include_str!("../../assets/drivers/root/boot.f"),
    ),
    (
        "root",
        "routine.f",
        include_str!("../../assets/drivers/root/routine.f"),
    ),
    (
        "root",
        "utils.f",
        include_str!("../../assets/drivers/root/utils.f"),
    ),
];

/// Boot: escreve os arquivos default desta versão do executável onde ainda
/// não existirem (nunca sobrescreve os do usuário). Retorna quantos criou.
pub fn ensure_default_drivers(paths: &Paths) -> Result<usize> {
    write_default_drivers(paths, false)
}

/// Configurações: **força** a recriação dos drivers padrão, sobrescrevendo
/// os arquivos shipped em `<raiz>/drivers/`. Drivers extras do usuário
/// (arquivos com outros nomes) não são tocados. Retorna quantos reescreveu.
pub fn force_default_drivers(paths: &Paths) -> Result<usize> {
    write_default_drivers(paths, true)
}

fn write_default_drivers(paths: &Paths, overwrite: bool) -> Result<usize> {
    let mut written = 0usize;
    for (subdir, filename, contents) in DEFAULT_FILES {
        let dest = paths.drivers_dir().join(subdir).join(filename);
        if dest.exists() && !overwrite {
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
        }
        std::fs::write(&dest, contents).map_err(|e| FogueiraError::io(&dest, e))?;
        written += 1;
    }
    // `misc/` não tem arquivo shipped: a pasta nasce vazia (libs do
    // usuário/da comunidade vivem ali, fora da seleção de domínio).
    let misc = paths.drivers_dir().join("misc");
    std::fs::create_dir_all(&misc).map_err(|e| FogueiraError::io(&misc, e))?;
    Ok(written)
}
