# 2026-12-11 — Auditoria v2: fixes, split de docs, backlog e publicação depois

## Objetivo

Auditoria do repositório contra `RULES.md` e execução dos cards
aprovados de 2026-12-11 (lotes já aplicados no working tree ao longo do
dia + este lote de documentação), sem commit/tag/push nesta sessão.

## Decisões dos 9 cards (2026-12-11)

- **Cards aprovados e executados** nos lotes do dia: filtro de domínio
  `module` na GUI; guardas de profundidade do Fogo; i18n com 417
  chaves/idioma; higiene de comentários/strings. Este lote executou o
  **Card 7** (split completo de documentos, um fato/um dono), o
  **Card 5** (ajuste documental do fallback embutido) e o registro do
  **Card 6** no backlog (sem implementar nada).
- **Card 6 = backlog**: semântica indefinida p/ combinações
  `root`+`runtime` e `root`+`module`; falta teste do gate `runtime`.
  Registrado em `docs/STATUS.md` (limitações, pós-v2.0.0).
- **Card 9 = publicar depois**: nenhum commit, `git add`, tag ou push
  nesta sessão (publicar é tarefa separada, posterior).

## O que foi implementado, por lote

- **Filtro de domínio na GUI:** a seleção genérica filtra
  `c != "module"` também na GUI (nenhum seletor lista driver `module`);
  regra em `RULES.md`, resumo em `docs/ARCH.md` §5.7 (ponteiro).
- **Guardas do Fogo:** `MAX_PARSE_DEPTH = 640` e
  `MAX_AST_HEIGHT = 100` (`parser.rs`), `MAX_JSON_DEPTH = 256`
  (`stdlib.rs`), erro tipado localizado; tetos registrados em
  `docs/FOGO/implementacao.md` §8. Limitação antiga "parser sem limite"
  removida de `docs/STATUS.md`.
- **i18n:** 405 → **417 chaves/idioma** (cards 3+4: −5 mortas +17 novas
  via `Text`); conferido nos 9 JSONs shipped (417 chaves fora o `meta`).
  `docs/STATUS.md`/`docs/ARCH.md` citam 417.
- **Higiene:** strings via `Text`, comentários-ponteiro atualizados;
  `crates/core/src/lib.rs` passou a apontar `docs/ARCH.md` §3.2 (só
  comentário, zero mudança de comportamento).
- **Split de docs (Card 7):** `docs/PLAN.md` virou índice curto;
  arquitetura migrou p/ `docs/ARCH.md` (novo), estado/próximos/
  limitações/marcos p/ `docs/STATUS.md` (novo); mapa de donos
  formalizado em `AGENTS.md` §Documentação e regra de um-fato-um-dono
  em `RULES.md` §Documentação. Contrato duplicado de `download(ctx)`
  saiu de ARCH (dono único `docs/FOGO/contratos.md` §6.2.5, âncoras
  "na 0.1.0"/"nesta versão" removidas); árvore §3.2 corrigida
  (`languages/text_key.rs` é o dono do `key()`); intervalo shipped da
  rotina corrigido (30000 ms; 5000 ms é só o fallback do host).
- **Fallback embutido (Card 5, só doc):** `RULES.md` §"Idiomas
  humanos são dados" e `AGENTS.md` §i18n descrevem o comportamento
  real — embutido (sempre por `meta.default`, nunca por nome) é
  fallback quando `tr_default` falha por caminhos irresolvíveis **ou**
  quando nenhum `meta.default` é descoberto em disco. Código inalterado.

## Verificação

- Checklist §1–§12 do PLAN antigo com destino por seção (relatado na
  entrega da tarefa); grep final de refs "PLAN §" só com ponteiros ao
  índice; links relativos novos conferidos contra arquivos existentes;
  `cargo check --workspace` após tocar comentário em `.rs`.

## Próximos passos

- Card 9: publicar (commit/tag/push) em tarefa separada, quando pedido.
- Card 6 permanece backlog pós-v2.0.0 em `docs/STATUS.md`.
