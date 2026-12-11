# 2026-12-11 — Auditoria do RULES.md, correções por cluster e diagnóstico de performance

## Objetivo

Auditar o projeto contra o `RULES.md` por área, corrigir os desvios
encontrados (exceto performance, diagnosticada à parte sem aplicar
correções) e registrar o diagnóstico de performance para sessões
futuras.

## O que foi feito

### 1. Auditoria do RULES.md

Por 4 subagentes (core, GUI, drivers, docs), lendo o código antes de
julgar. Veredito: invariantes centrais OK, nenhuma violação alta;
as médias eram drift de doc e as baixas eram de margem.

### 2. Correções aplicadas (agentes por cluster de arquivos)

- **Docs (`PLAN`/`AGENTS`/`RULES`/`FOGO`):** paths `instances/`/
  `natives`, árvore do PLAN §3.2, refs FOGO §6 → contratos,
  sandbox §5.7, `thiserror` → `Display` manual, exceções conscientes
  (fallback de idioma embutido, marca `Fogueira`, licenças via
  `build.ps1`), contratos dos 12 `.f` shipped, `content_paths`
  obrigatória.
- **SESSIONS índice:** +3 entradas faltantes, −1 duplicada.
- **Core:** `text.rs` 859 → 445 linhas (`key()` → `text_key.rs`);
  comentários velhos em `lib`/`instance`/`java manager`; comentário
  de fallback em `languages.rs`.
- **GUI:** `safe_text` no rodapé, nos pickers e na conta;
  mojibake 52 → 0 em `update.rs`.
- **Drivers:** `boot.f` com isolamento por fase/dono; `utils.f` com
  capabilities só `["register"]`; headers dos 9 `.f` → `contratos.md`.

### 3. Diagnóstico de performance (sem correções aplicadas)

Equipe de 3 agentes read-only; **SEM correções de perf aplicadas
nesta sessão — diagnose only**.

Causa-raiz medida: parser do Fogo chama `tr_default()` eager por
`expect`/map-entry, re-lendo e re-parseando os 9 JSONs (~20
parses/chamada) — registry load de ~2 s em release / ~13,5 s em
debug, 3–5 loads por Play, load síncrono na UI thread ao navegar
para Explore.

Secundários: Tick de 250 ms com rebuild; pickers filtram tudo e
renderizam (cap 200); listas sem teto; log com flush por linha em
2 arquivos; curl = 1 processo + 3 temp files/request; loader plan
com refetch (jar do Forge 2× via `archive.json_at`); SHA1 rehash
total por Play; content scan abre o zip até 4×/jar + update-check
com curl sequencial; delete com `remove_dir_all` na UI thread.

Próximos passos sugeridos (não executados): cache/lazy do
`tr_default` no parser; registry cache por thread/App; parse único
probe+full; cache de `LoaderPlan`; transport pooled/streaming.

### 4. Verificação

`cargo fmt`; `cargo check -p fogueira-core`/`-p fogueira`;
testes `boot` 5 passed, `lib` 34 passed; workspace test na revisão
do orquestrador.
