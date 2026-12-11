# 2026-12-10 — Capacidade `module` como filtro de domínio, `misc/` carimbada no loader

## Objetivo

1. A capacidade **`module` existe** de novo — não como gate de
   namespace (isso é `register`), mas como o filtro genérico da
   seleção de drivers: `c != "module"`.
2. `misc/` vira a única exceção por pasta, concentrada no loader
   do Fogo: tudo que nasce em `misc/` ganha `module`
   automaticamente; a partir daí ninguém checa pasta de novo.

## Decisões de implementação

- `Driver::load` (`drivers.rs`): se `subdir == "misc"` e o meta
  não declarou `module`, adiciona à lista de capacidades (sem
  duplicar). É o único lugar que conhece a pasta com essa regra.
- `Driver::is_domain_driver()` vira `!has_capability("module")`
  (+ `is_module()`); a visão read-only `runtime` também passou a
  checar `!is_module` em vez de `subdir != "misc"`.
- Callback genérico no registro: `DriverRegistry::iter_where(pred)`
  — todos os seletores de domínio (`with_capability`,
  `first_with_capability`, `infos`, `java_load_driver`,
  `default_java_detector`) são `iter_where(|d|
  d.is_domain_driver() && …)`. Os chamadores fora do registro
  (`java/manager`, `content`) já usavam `is_domain_driver()` e
  herdaram o filtro por capacidade sem mudança.
- `by_id` continua busca específica sem filtro (é o acesso
  citável por `meta.id`; `module` só sai da seleção de domínio).
- Declarar `module` num driver de `find/`/`load/` tira do
  domínio do mesmo jeito — folder não participa mais da regra.

## Verificação

- Teste `registro_usa_capacidade_register_e_protege_as_demais`
  (`drivers/tests.rs`) estendido: lib de `misc/` sem declarar
  `module` sai carimbada (`is_module()`, fora de infos/`loader`);
  driver com `module` explícito em `find/` também fica fora de
  `infos`/`with_capability("source")`; `iter_where(c != "module")`
  bate com o tamanho de `infos()`.
- `cargo test --workspace`, `cargo clippy`, `cargo fmt` limpos
  (ver registro final da tarefa).
- `target/` limpo com `cargo clean` (build pesada ~12 GB; o
  próximo build recompila do zero).

## Nota histórica

Supera parcialmente `2026-12-10-register-network-misc.md`:
lá `module` tinha sumido por completo e a exclusão de `misc/`
era por pasta (`subdir != "misc"` em cinco lugares do registro
mais os chamadores). Agora a regra é uma só — capacidade.
