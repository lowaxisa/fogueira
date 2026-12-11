# 2026-12-10 — Fontes Noto embutidas, glyphs ASCII, Fogo try/except, auditoria de drivers

Continuação da fase pré-lançamento (0.1.1), feita em partes commitadas.

## Commits desta sessão

1. `fix(gui)`: fontes Noto embutidas + glyphs ASCII (`>` e `[]`/`[[]]`).
2. `feat(fogo)`: `try ... except [nome] ... end`.
3. `fix(drivers)`: achados da auditoria por subagentes (abaixo).
4. `docs`: PLAN/FOGO/sintaxe + esta sessão.

## 1. Crash ao abrir o seletor de idioma

O log (`target/fogueira-test-home/logs/`) mostrava o panic exato:

```
PANIC: panicked at cosmic-text-0.12.1/src/glyph_cache.rs:92:18:
attempt to add with overflow
```

Abrir o seletor renderiza os nomes nativos dos 9 idiomas (árabe, CJK,
cirílico) via fallback de fonte do sistema — e a cache de glifos
estourava. Correção: **fontes embutidas**, sem depender do sistema:

- Baixadas de `google/fonts` as variáveis Noto Sans, Noto Naskh Arabic,
  Noto Sans JP e Noto Sans SC; pinadas no peso 400 e **subsetadas**
  (só os caracteres dos idiomas shipped + faixas Latim/Grego/Cirílico/
  Árabe/Kana/Han usados): ~1,1 MB no total.
- Em `crates/gui/assets/fonts/*-Regular.ttf`, registradas no builder do
  iced com `.font(...)` e `.default_font("Noto Sans")`.
- Licença **OFL-1.1 completa por família** em
  `crates/gui/assets/fonts/OFL.txt` (e resumo em `LICENSES.md`).

Glyphs exóticos removidos da UI (não dependem mais de fonte nenhuma):

- Marcador de página atual (e dos seletores): `▶` → `>`.
- Minimizar/maximizar: `❐`/`▢` → quadrado ASCII simétrico
  `[]` (maximizar) e `[[]]` (restaurar).

## 2. `try`/`except` no Fogo

```
try
  stmt
except nome        // nome opcional
  stmt
end
```

Erro de execução no corpo pula para o tratador com a mensagem formatada
ligada a `nome`; `return`/`break` não são capturados; erro dentro do
tratador propaga; aninhamento funciona. Lexer (`try`/`except`), AST
(`Stmt::Try`), parser (bloco para em `except`) e interpretador.
Teste `try_except_captura_e_propaga`.

## 3. Auditoria dos drivers shipped (3 subagentes, só leitura)

Achados aplicados (os demais viraram limitação registrada no PLAN §8):

- `mojang.f`: `${user_properties}` normalizado para `{}` nas eras
  moderna e legada.
- `temurin.f`: Adoptium espera `os=mac` (o host manda `macos`) →
  traduzido; macOS ARM sem build Temurin 8 tenta `x64` (Rosetta).
- `fabric.f`: `loader_versions` usa o endpoint por versão do jogo;
  `mav_path` com guard; barra final da URL normalizada; lib ruim é
  isolada com `try/except` em vez de abortar o plano.
- `quilt.f`: idem guards; `stable` derivado do sufixo (o v3 não tem o
  campo — antes era `nil` e tudo parecia instável).
- `forge.f`/`neoforge.f`: URL de artifact vazia/ausente preenchida via
  Maven (antes entrava vazia e falhava no download); `data` com
  coordenada `[g:a:v@ext]` vira arquivo Maven baixável (antes o
  processor recebia o literal); tokens `{MINECRAFT_JAR}`→`{minecraft}`
  e `{SIDE}`→`client`; NeoForge para MC 26.x usa a versão cheia como
  prefixo (e aceita ids de 2 partes); `stable` sem sufixo `-`.
- `boot.f`: `try/except` por arquivo (um JSON corrompido não bloqueia
  os demais); sufixo `.json` case-insensitive só no fim do nome; stem
  sem truncar em ponto; casamento por apelido normalizado
  (`en.json`/`pt-br.json`); escrita atômica (temp + `fs.rename`);
  locais renomeados para não sombrear `meta`/`metas`.
- `modrinth.f` e `routine.f`: OK, sem achados.

Limitações restantes dos processors (registradas no PLAN §8): tokens
`{INSTALLER}`/`{ROOT}` sem substituto no host e entradas `data`
internas do installer (`/data/...`) — exigem API nova na stdlib/host.
