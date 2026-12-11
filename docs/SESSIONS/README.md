# Sessões de trabalho (SESSIONS)

A documentação do projeto vive em `docs/`:

- `PLAN.md` — índice curto de documentos (donos em `STATUS.md`/`ARCH.md`);
- `FOGO.md` — índice da linguagem Fogo → `FOGO/*.md`;
- `SESSIONS/` — **este diretório**: um arquivo por sessão de trabalho
  (histórico narrado, não é fonte de status).

## Convenção

- Um arquivo por sessão: `AAAA-MM-DD-<slug-curto-em-ingles>.md`
  (ex.: `2026-12-09-phase-1-vanilla.md`).
- Cada arquivo registra: objetivo, o que foi feito, decisões importantes e
  próximos passos.
- Ao concluir uma sessão/fase, criar ou atualizar o arquivo da sessão **na
  mesma tarefa** do código (ver regra no `AGENTS.md`).
- Roadmap e checkboxes continuam no `STATUS.md`; aqui é o histórico narrado.

## Índice

- [2026-12-09 — Fundação, Fogo e drivers de fonte](2026-12-09-foundation-and-fogo.md)
- [2026-12-09 — Fases 1–2: vanilla, JVM e driver `game`](2026-12-09-phase-1-2-vanilla-jvm.md)
- [2026-12-09 — GUI Iced, logs, cache e git](2026-12-09-iced-gui-and-fixes.md)
- [2026-12-09 — Fase 3.5: drivers Fabric/Forge/Quilt/NeoForge](2026-12-09-phase-3-5-loaders.md)
- [2026-12-09 — Fase 4: conteúdo, registro de drivers e seletor](2026-12-09-phase-4-content-and-architecture.md)
- [2026-12-09 — Limpeza e coerência](2026-12-09-cleanup-and-coherence.md)
- [2026-12-09 — Textos tipados (JSON → enum Text)](2026-12-09-typed-translations.md)
- [2026-12-09 — Correções: i18n do núcleo, conteúdo, jobs e estado da GUI](2026-12-09-fixes-i18n-jobs-state.md)
- [2026-12-09 — FINAL STEP: auditoria, polimento e release 0.1.0](2026-12-09-release-final-step.md)
- [2026-12-09 — Correção pós-release: `--proto` do curl + legado pré-1.13](2026-12-09-release-curl-proto-crash.md)
- [2026-12-10 — Confirmação de exclusão, checagem de updates, Jogar seguro, args Java por instância, `drivers/`, settings por usuário, paginação](2026-12-10-confirm-updates-drivers-settings.md)
- [2026-12-10 — Sem Jogar seguro, sem memória/args no Rust, UUID aleatório regenerável/personalizado](2026-12-10-remove-safe-play-java-args-uuid.md)
- [2026-12-10 — Pastas por nome literal, UUID v3/v4/personalizado, Conta enxuta](2026-12-10-username-folders-uuid-kinds.md)
- [2026-12-10 — Sem migração, ícone no exe, `build.ps1` Windows+Linux x86_64, licenças regeneradas](2026-12-10-build-script-multiplatform.md)
- [2026-12-10 — UUID fora do log, overlay sem usuário, Jogar/Parar exclusivos, janela sem decorações do SO, `build.ps1` regenera licenças sempre, endurecimento de paths](2026-12-10-uuid-overlay-custom-window.md)
- [2026-12-10 — Overlay usuário vs. usuário+instância, arrastar pela barra inteira, tela cheia F11](2026-12-10-instance-overlay-f11-fullscreen.md)
- [2026-12-10 — Overlay no Explorar, reescrita forçada de idiomas, 9 idiomas](2026-12-10-explore-overlay-force-languages-9-languages.md)
- [2026-12-10 — Fase pré-lançamento: rotinas (boot/routine/register_call/fs), idiomas por meta, mojang todas as eras](2026-12-10-prerelease-routines-languages-mojang.md)
- [2026-12-10 — Fontes Noto embutidas, glyphs ASCII, Fogo try/except, auditoria de drivers](2026-12-10-fontes-try-except-auditoria-drivers.md)
- [2026-12-10 — Glyphs restaurados, fontes v2 (Symbols 2 + Han completo), auditoria pós-quebra](2026-12-10-glyphs-restaurados-fontes-v2-auditoria.md)
- [2026-12-10 — RULES.md, iced 0.14, 1.8.9 abre (via driver), performance Sobre/Console](2026-12-10-iced014-rules-perf-189.md)
- [2026-12-10 — Categorias find/load/root, vanilla.f, mods no meta, RULES.md fechado](2026-12-10-categorias-find-load-root.md)
- [2026-12-10 — Instâncias por nome em instances/<nome>/ (game dir direto), sem UUID no caminho](2026-12-10-instances-por-nome.md)
- [2026-12-10 — Registro entre módulos renomeado (`register_function_call`/`register_function_export`, capacidade `module`), regra de documentação sempre, resíduos corrigidos](2026-12-10-module-register-docs-residues.md)
- [2026-12-10 — Namespaces por capacidade (`register`/`network`, `core`/`module` fora), pasta `misc/`, RULES só regras](2026-12-10-register-network-misc.md)
- [2026-12-10 — Capacidade `module` como filtro de domínio (`c != "module"`), `misc/` carimbada automaticamente no loader, `target/` limpo](2026-12-10-module-filter-misc-auto.md)
- [2026-12-10 — Preparação da v2: leitura completa (subagentes), squash temático, WIP fatiado, tags v1/v2, Cargo 2.0.0](2026-12-10-v2-preparation.md)
- [2026-12-10 — Polimento pré-push da v2: diagnósticos via Text, gating estrito do register, -cp/major nos drivers, content_paths obrigatório](2026-12-10-v2-polish-details.md)
- [2026-12-11 — Auditoria do RULES.md, correções por cluster e diagnóstico de performance (sem correções de perf)](2026-12-11-rules-audit-fixes-perf-diagnosis.md)
- [2026-12-11 — Correções de performance: parser lazy/parse único, cache de dicionário, I/O em lote e ticks da GUI](2026-12-11-performance-fixes.md)
- [2026-12-11 — Auditoria v2: filtro module na GUI, guardas Fogo, i18n 417, split PLAN→ARCH/STATUS/índice, Card 6 backlog, Card 9 publicar depois](2026-12-11-v2-audit-fixes.md)
- [2026-12-11 — Teto de 600 + responsabilidade única (RULES.md), modularização dos godfiles, variáveis FOGUEIRA_HOME/NO_PORTABLE/meta.default e docs críticos](2026-12-11-godfile-600-modularization.md)
- [2026-12-11 — Registro vira builtin direto (`function_export`/`function_call` sem capacidade), namespaces por união de capacidades do meta](2026-12-11-register-builtin-namespaces.md)
- [2026-12-11 — Explorar sob o mesmo overlay de mods não suportados do Conteúdo](2026-12-11-explore-mods-overlay.md)
- [2026-12-11 — HOTFIX v2.0.1: auditoria integral, crates base/fogo e correções críticas](2026-12-11-v2.0.1-hotfix-crate-split.md)
