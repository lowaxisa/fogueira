//! Rotinas `root` agendadas (boot + periódicas) do registro de drivers.
//! Extraído de `drivers.rs`: responsabilidade única — serviços root.
//! O mecanismo é genérico; a regra mora no `.f` (RULES.md).

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use super::{DEFAULT_ROUTINE_INTERVAL_MS, DriverRegistry};
use crate::fogo::value::Value;
use crate::paths::Paths;

/// Contexto padrão das rotinas (`boot(ctx)`/`routine(ctx)`).
fn routine_ctx(root: &Path) -> Value {
    let mut map = HashMap::new();
    map.insert("root".to_string(), Value::str(root.display().to_string()));
    Value::map(map)
}

/// Boot: chama os `start_on_boot` dos roots aceitos que declaram
/// `start_on_boot = true` no meta (o `boot.f` shipped incluso) —
/// **sem ordem definida**, depois da semeadura. Erro de um é logado
/// e não derruba o boot. Retorna quantos rodaram.
pub fn run_routines_boot(paths: &Paths) -> usize {
    let Ok(registry) = DriverRegistry::load(paths, crate::http::default_client()) else {
        return 0;
    };
    let mut ran = 0usize;
    for driver in &registry.drivers {
        if !driver.start_on_boot || !driver.has_function("start_on_boot") {
            continue;
        }
        match driver.call("start_on_boot", routine_ctx(paths.root())) {
            Ok(_) => ran += 1,
            Err(err) => {
                crate::logging::error(crate::languages::tr_default(
                    crate::languages::Text::CoreLogBootRoutineFailed,
                    &[("id", driver.id.clone()), ("error", err.to_string())],
                ));
            }
        }
    }
    ran
}

impl DriverRegistry {
    /// Roda as rotinas periódicas vencidas (`routine(ctx)` a cada
    /// `routine_sleep_time` do meta; a primeira vez roda no primeiro tick).
    /// Chamado no tick da GUI. Erro de uma rotina é logado e não
    /// derruba as demais. Retorna quantas rodaram.
    pub fn run_due_routines(&self) -> usize {
        let now = Instant::now();
        let mut ran = 0usize;
        for driver in &self.drivers {
            if !driver.is_routine || !driver.has_function("routine") {
                continue;
            }
            let interval = std::time::Duration::from_millis(
                driver
                    .routine_sleep_time
                    .unwrap_or(DEFAULT_ROUTINE_INTERVAL_MS),
            );
            let due = {
                let last = self.last_routine_run.borrow();
                last.get(&driver.id)
                    .is_none_or(|t| now.duration_since(*t) >= interval)
            };
            if !due {
                continue;
            }
            match driver.call("routine", routine_ctx(&self.root)) {
                Ok(_) => ran += 1,
                Err(err) => {
                    crate::logging::error(crate::languages::tr_default(
                        crate::languages::Text::CoreLogRoutineFailed,
                        &[("id", driver.id.clone()), ("error", err.to_string())],
                    ));
                }
            }
            self.last_routine_run
                .borrow_mut()
                .insert(driver.id.clone(), now);
        }
        ran
    }
}
