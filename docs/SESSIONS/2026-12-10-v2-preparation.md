# 2026-12-10 — Preparação da v2 (marco único, squash temático, WIP fatiado)

## Objetivo

Criar o marco **preparação da v2** sob o novo versionamento de número
único (`v1`, `v2`, `v3`…), limpando os 28 commits bagunçados após
`963c7af` ("chore: prepare project for 0.1.1 release") e incorporando
a working tree suja (namespaces por presença: `register`/`network`,
`misc/` + filtro `module`, hardening de `fs`, textos i18n de contrato).

## Análise (leitura completa com 4 subagentes em paralelo)

- **Git:** `origin/main` em `62c3b0a`/`v0.1.0`; os 29 commits locais
  (incl. `963c7af`) nunca foram pushados — reescrita local sem
  force-push. Working tree: 55 arquivos (+1079/−645) + 6 untracked
  (`crates/core/src/drivers/tests.rs` + 5 sessões), nada staged.
- **Core:** registro por capacidade, Fogo completo, i18n por `meta`
  (310 chaves × 9 JSONs em paridade). Godfiles conhecidos:
  `stdlib.rs` 735 l., `parser.rs` 605, `interp.rs` 600,
  `drivers.rs` 653, `text.rs` 667.
- **GUI:** iced 0.14; overlay/F11/janela custom já no HEAD (sessões
  untracked já linkadas no índice — link quebrado no HEAD). WIP de
  GUI depende do core do WIP (`Text::CommonPlayer`, `ContentKind::ALL`).
- **Drivers/Fogo:** 12 `.f` shipped; `meta()` **sem campo de versão**
  (um `version=` seria ignorado em silêncio); `java_exe` não
  documentado em `docs/FOGO/` (resíduo registrado).
- **Commits agrupados A–J:** sólidos = E (iced 0.14), G (splits),
  H final (runtime unificado), I (fix Fabric), J final (pasta =
  identidade). Interinos: `237919b`/`6cc6265` (routines → find/load/root),
  `ecebe58` (fontes quebradas), `152abbb` (`load/runtime.f` apagado
  por `8bfc8e8`), `491fa7a`/`47ac0c5` (UUID/sufixo → `e6f58ad`).

## Decisões (usuário)

1. **Squash temático** dos 28 commits em âncoras finais (não manter
   o histórico interino, não esmagar tudo num prep só).
2. **Numeração:** tag `v1` retroativa em `62c3b0a` (mantendo
   `v0.1.0`) + tag `v2` na preparação + Cargo workspace `2.0.0`.
3. **WIP entra fatiado** no v2 (não fica em branch separada).
4. **Só release:** `meta()` de driver/idioma continua sem campo de
   versão (regra “sem versão na v1” de `docs/FOGO/evolucao.md`
   intacta); campo versionado de meta fica como passo futuro.

## Execução

- Backup local `backup/pre-v2-squash` → `e6f58ad` (pré-reescrita).
- `cargo test --workspace` no WIP: verde antes de fatiar.
- WIP fatiado em 6 commits sobre `e6f58ad`: capabilities+fogo+`.f`+testes
  → i18n contrato → GUI residual → docs sync → sessões → LICENSES.
- `git reset --hard 963c7af` + cherry-pick `--no-commit` por âncoras
  (`2371a3a`, `02a2475`, `4613ba3`, `1167226`, `02eb3ce`, `8bfc8e8`,
  `03ee25d`, `e6f58ad`), conferindo `git diff HEAD <âncora>` vazio a
  cada passo; replay dos 6 commits do WIP. Árvore final idêntica à
  pré-reescrita (`git diff HEAD e31ec36` vazio).
- Prep `chore: prepare project for v2 release`: Cargo `2.0.0` (+lock),
  PLAN §8/header, AGENTS resumo, README limitações, esta sessão.
- Tags anotadas: `v1` em `62c3b0a`, `v2` no commit de preparação.
  **Push não executado** (marco local; publicar é decisão do usuário).

## Verificação

`cargo check/test/clippy --workspace --all-targets` + `cargo fmt`
no estado final (ver relatório da sessão no chat).

## Pendências / próximos passos

- Push de `main` + tags `v1`/`v2` quando o usuário autorizar.
- Campo `version` no `meta()` (driver/idioma) + mecanismo genérico
  de upgrade no boot — hoje o seed nunca sobrescreve e drivers
  `core.*` de usuários quebram em silêncio pós-upgrade.
- Resíduos de doc menores: `PLAN.md:329` path de cache antigo,
  corpo do §8 sem runtime unificado/fix Fabric na narrativa,
  `java_exe` fora de `docs/FOGO/contratos.md`.
- Lacunas de teste: hardening `fs_api` (symlink), `process.*`,
  plano NeoForge/Quilt, `generic_runner.java_exe`.
