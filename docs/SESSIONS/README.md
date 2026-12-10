# Sessões de trabalho (SESSIONS)

A documentação do projeto vive em `docs/`:

- `PLAN.md` — plano, arquitetura e roadmap (fonte única de status);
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
- Roadmap e checkboxes continuam no `PLAN.md`; aqui é o histórico narrado.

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
