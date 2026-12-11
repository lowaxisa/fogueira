# 2026-12-10 — Glyphs restaurados, fontes v2 (Symbols 2 + Han completo), auditoria pós-quebra

O usuário reportou a aplicação "extremamente quebrada" após a sessão
anterior. Nova auditoria com 3 subagentes (GUI, Fogo/drivers, fontes)
e verificação direta no log/cmap das fontes.

## Diagnóstico confirmado

- O panic `cosmic-text glyph_cache.rs:92 overflow` **voltou** no log do
  exe da sessão anterior (17:18:06) — embutir subsets não bastou:
  qualquer glifo fora dos subsets (emoji, Hangul, Han não coletado,
  símbolos) caía no fallback de sistema e re-disparava o overflow.
- Verificação de cmap: a união dos 4 subsets **não tinha** `▶ ▢ ❐ ▾`
  (o Noto Sans fonte não possui esses glifos; JP/SC têm `▶▢` mas os
  subsets não incluíam a faixa). JP/SC também estavam como instância
  **"Thin"** no nome (peso correto 400 nos outlines, nome errado).

## Commits desta sessão

1. `fix(gui)`: glyphs restaurados + fontes v2 + `safe_text`.
2. `fix(fogo,drivers)`: regressões da auditoria (abaixo).
3. `docs`: esta sessão + PLAN/AGENTS.

## 1. Glyphs e fontes v2

- Restaurados: marcador de página atual `▶` (nav e seletores) e
  maximizar/restaurar `❐`/`▢` como antes.
- Nova fonte **Noto Sans Symbols 2** (estática, OFL-1.1 em
  `OFL.txt`) com `▶ ▢ ❐ ▾ ✓ ★` etc.
- Subsets refeitos: faixas de símbolos estendidas no Sans, Ext-A no
  JP, **Han unificado completo no SC** (~10 MB — nomes de mods em
  chinês sem fallback), nomes de família corrigidos (sem "Thin").
- `ui::safe_text`: remove caracteres fora da cobertura embutida
  (emoji fora do BMP, Hangul, Indic...) — aplicado aos valores de
  `tr_repl` e nos sinks diretos (console do jogo, versões do Explorar,
  nomes de idioma/driver). Sem fallback de sistema = sem overflow.
- `labeled_input` mais estreito (estourava a largura mínima);
  `Quit` e `delete_user` matam o jogo antes de sair/remover
  (este último ficou SEM commitar: o arquivo tem WIP do usuário).

## 2. Fogo: regressões do try/except

- Catch restaura steps/depth salvos (erro de limite era incapturável:
  o handler estourava no primeiro tick).
- Nome do `except` só na mesma linha (senão consumia o Ident seguinte).
- Bloco do try para em `except`; demais blocos não (erro "esperado
  'end'" no lugar certo).
- Handler é filho do escopo do try; `try`/`except` aceitos como
  identificador em campos/chaves/parâmetros.

## 3. Drivers/host

- forge/neoforge: processor com `jar` nil é pulado (antes o plano
  inteiro era rejeitado pelo host); args não-string ignorados.
- Host (`loaders/plan.rs`): valor de `data` também resolve relativo à
  **raiz** (onde `files` baixa), não só a `libraries/` — os arquivos
  de coordenada entre colchetes eram baixados num lugar e procurados
  em outro.
- fabric/quilt: guard p/ `lib.url == ""`; quilt: `entry.version` nil
  não derruba `loader_versions`.
- neoforge: prefixo de 2 partes só p/ major ≥ 26.
- forge: guard de tipo nos `promos`.
- temurin: fallback Rosetta também quando a lista vem vazia (200 sem
  builds), não só em 404.
- boot.f: casamento por `id` além dos apelidos.

## Não tratado (registrado, incerto/sem API)

- Estado da janela (maximizado/tela cheia) é otimista no `App`, sem
  assinatura de eventos da janela — pode dessincronizar com snap do SO.
- Console sem scroll automático pro fim; contadores dos pickers
  reportam a lista filtrada inteira (truncada em 200 na exibição).
- `OpenLogs` usa `explorer` (só Windows).
