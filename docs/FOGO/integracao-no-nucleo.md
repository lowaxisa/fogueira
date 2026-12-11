# Integração no núcleo

Todas as capacidades são implementadas sobre o registro genérico
(`crates/core/src/drivers.rs`):

```
drivers.rs       # DriverRegistry: lê .f do disco, indexa por id/capacidade
drivers/seed.rs  # tabela de seed do boot + ensure/force_default_drivers
drivers/routines.rs # rotinas root (start_on_boot/routine) pelo mecanismo genérico
sources/         # FogoSource -> trait ModSource (tipos normalizados)
loaders/mod.rs   # FogoLoader -> LoaderPlan (+ content_paths)
loaders/plan.rs  # executor de planos (libraries/files/processors)
java/            # FogoRuntime -> candidatos + flags; manager executa download/extração
minecraft/game.rs# FogoGame -> GamePlan
```

- Adaptadores convertem `Value` ↔ tipos normalizados, chamam a função e
  validam o resultado; planos são traduzidos para structs Rust e executados
  pelo núcleo. O núcleo nunca ramifica por nome de driver.
- Erros de um driver não derrubam o app: viram erro daquela capacidade.
- Semeação, recriação forçada e precedência dos drivers no disco:
  [`docs/ARCH.md`](../ARCH.md) §5.7 (dono único).
