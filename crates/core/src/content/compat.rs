//! Inicialização compatível: desativa o que não serve para a versão/loader
//! atuais (metadado de cada mod + dependências ausentes). Shaders sem
//! metadado nunca são desativados automaticamente.
//!
//! O núcleo não conhece nenhum loader pelo nome: o id de dependência do
//! loader vem do driver dele (`loader_dep_id`) e o limite de `pack_format`
//! vem do driver do jogo (`pack_format_max`). Sem essas declarações, só as
//! dependências do jogo (`minecraft`, canônico nos metadados) e de mods
//! presentes são avaliadas.

use std::collections::HashSet;
use std::rc::Rc;

use crate::error::Result;
use crate::http::HttpClient;
use crate::instance::Instance;
use crate::paths::Paths;
use crate::sources::ContentKind;

use super::index::set_enabled;
use super::scan::InstalledContent;
use super::version_range::satisfies;

pub fn apply_compatible_init(
    paths: &Paths,
    instance: &Instance,
    installed: &[InstalledContent],
    http: &Rc<dyn HttpClient>,
) -> Result<Vec<String>> {
    let registry = crate::drivers::DriverRegistry::load(paths, http.clone()).ok();
    let loader_dep_id = registry
        .as_ref()
        .and_then(|registry| registry.by_id(&instance.loader.kind))
        .and_then(|driver| crate::loaders::FogoLoader::new(driver).loader_dep_id());
    let pack_max = registry
        .as_ref()
        .and_then(|registry| registry.first_with_capability("game"))
        .and_then(|driver| crate::minecraft::game::pack_format_max(driver, &instance.game_version));

    let mut present_ids: HashSet<String> = HashSet::new();
    for item in installed {
        if item.enabled
            && let Some(id) = item.metadata.as_ref().and_then(|meta| meta.id.clone())
        {
            present_ids.insert(id);
        }
    }

    let mut disabled_now = Vec::new();
    for item in installed {
        if !item.enabled {
            continue;
        }
        let incompatible = match item.kind {
            ContentKind::Mod => {
                let Some(metadata) = &item.metadata else {
                    continue;
                };
                let mut bad = false;
                for (dep, range) in &metadata.depends {
                    if dep == "minecraft" {
                        if !satisfies(&instance.game_version, range) {
                            bad = true;
                        }
                    } else if dep == "java" {
                        continue;
                    } else if loader_dep_id.as_deref() == Some(dep.as_str()) {
                        if let Some(loader_version) = &instance.loader.version
                            && !satisfies(loader_version, range)
                        {
                            bad = true;
                        }
                    } else if !present_ids.contains(dep) {
                        bad = true;
                    }
                    if bad {
                        break;
                    }
                }
                bad
            }
            ContentKind::Resourcepack => item
                .pack_format
                .map(|format| pack_max.map(|max| format > max).unwrap_or(false))
                .unwrap_or(false),
            ContentKind::Shader | ContentKind::Datapack | ContentKind::Modpack => false,
        };
        if incompatible {
            let from = instance
                .game_dir(paths)
                .join(&item.subdir)
                .join(&item.filename);
            let mut disabled_name = item.filename.clone();
            disabled_name.push_str(".disabled");
            let to = from.with_file_name(disabled_name);
            std::fs::rename(&from, &to).map_err(|e| crate::error::FogueiraError::io(&from, e))?;
            set_enabled(&instance.dir(paths), &item.base_filename, false)?;
            disabled_now.push(item.base_filename.clone());
        }
    }
    Ok(disabled_now)
}
