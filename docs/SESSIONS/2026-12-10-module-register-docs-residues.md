# 2026-12-10 — Registro entre módulos renomeado (`module`), regra de documentação, resíduos corrigidos

## Objetivo

1. Desambiguar o registro entre módulos Fogo: quem **chama** vs. quem
   **exporta**, e quem tem acesso a quê.
2. Fixar no `RULES.md` que tudo é documentado **e atualizado sempre**,
   na mesma tarefa.
3. Corrigir os resíduos da auditoria de leitura do projeto (drift de
   docs, `path.exists` aberto, mensagens hardcoded, migração no Rust).

## O que foi feito

- **API `core` renomeada** (`crates/core/src/fogo/stdlib.rs`):
  - `core.register_function_call(registro, função, args)` — acessível
    a **qualquer** módulo chamar função de alguém do registro.
  - `core.register_function_export(["nome", ...])` — exporta as
    funções **deste** arquivo ao registro.
  - Gate da exportação: capacidade **`module`** no `meta()`
    (qualquer categoria de pasta), não mais ser `root` aceito
    (`drivers.rs`: `can_export_functions`; campo `is_root` removido).
    Ser `root` sozinho não exporta nada.
  - Nomes legados `register_call`/`allow_register_call_functions`
    seguem como aliases.
  - Shipped: `utils.f`/`routine.f` declaram `["root", "module"]` e
    usam os nomes novos; `boot.f` chama via `register_function_call`.
  - Teste do registro estendido: exportador `module` em `find/`
    exporta, alias legado chama, sem `module` nada é registrado,
    `secret` fora da lista continua erro.
- **Regra de documentação** (`RULES.md`, com ponteiro no `AGENTS.md`):
  nova seção "Documentação: tudo documentado, sempre" — cada coisa
  documentada na doc competente (RULES/AGENTS/PLAN/FOGO/SESSIONS/.f/
  Text+JSONs), doc desatualizada = tarefa incompleta, drift = bug.
- **Resíduos corrigidos:**
  - Docs: iced 0.13→0.14 (AGENTS/PLAN); PLAN §3.2/§4/§5.5 (instância
    sem id/UUID, pasta é a identidade, árvore com `fs_api`/`super_api`/
    `text_from`); FOGO `routines`→`root`+`module` e typo
    `start_on_start_on_boot`; `stdlib.md` exigia `"routines"` (é
    `"root"`); comentário do `temurin.f` apontava `load/temurin.f`
    inexistente (é o `generic_runner.f`).
  - `path.exists`: saiu da stdlib universal — só drivers `runtime`
    (visão `java/`) e `root` aceito o recebem
    (`stdlib::install_path_exists`).
  - Mensagens hardcoded em PT nos adaptadores (10 sites:
    loaders/game/java/sources) viraram variantes `Text`
    (`core.error.contract_not_list/map`, `source_*_no_id/url`),
    com as 7 chaves novas nos 9 idiomas (311 chaves, paridade ok).
  - Migração do `settings.json` legado saiu do Rust (`manage.rs`):
    agora é a rotina `root/boot.f` (`migrate_legacy_settings`, usa
    o `active` do `accounts.json`); a GUI só roda as rotinas de boot
    ao criar a 1ª conta. Teste de boot cobre a migração.
  - `fs`: symlink que escapa da raiz agora é erro (checagem
    canônica em `fs_resolve` + `list_recursive`); `fs.remove("")`
    recusado (não apaga a raiz).
  - GUI: "Abrir pasta de logs" multiplataforma
    (explorer/open/xdg-open); defaults `"Player"`/`"Vanilla"` via
    `Text` (`common.player` novo nos 9 idiomas); fallback de tipos
    do Explorar derivado de `ContentKind::ALL`; `safe_text` no nome
    do idioma e no nome da fonte.

## Verificação

- `cargo test --workspace`: 57 passed (56 + teste novo de migração
  de settings), 3 ignored (live). `cargo fmt --all` e
  `cargo clippy --workspace --all-targets` limpos. Auditoria do diff
  contra o `RULES.md` (subagente): aprovado — único conserto pedido
  era o `LICENSES.md` defasado (iced 0.13), regenerado do grafo do
  Cargo no formato do `build.ps1` (519 deps, 5 fontes OFL).

## Próximos passos

- Nada novo: pendências continuam as do PLAN §8 (Forge/NeoForge ao
  vivo, update de modpack importado, assets pré-1.6).
