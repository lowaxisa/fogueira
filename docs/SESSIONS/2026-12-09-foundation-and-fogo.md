# 2026-12-09 — Fundação, Fogo e drivers de fonte

## Objetivo

Esqueleto do workspace + a sub-linguagem **Fogo** funcional, com o driver
Modrinth rodando de verdade — sem nenhum endpoint de fonte hardcoded no Rust.

## O que foi feito

- Workspace `fogueira-core` (sem GUI) + `fogueira` (binário), com `paths`,
  `error`, `settings`, `accounts` (UUID offline MD5) e `instance`.
- Interpretador Fogo completo em `crates/core/src/fogo/`: lexer, parser
  (recursive descent + Pratt), AST, valores, ambiente, avaliador
  tree-walking com limites (5M passos / profundidade 200) e sandbox
  (só HTTP/JSON, sem FS/processos).
- Stdlib Fogo: `http`, `json`, `env` (só `FOGUEIRA_*`), `str`, `url`, `log`,
  `len`, `push`, `keys`, `range`, `error`, `assert`.
- Transporte HTTP injecável (`http.rs`): `CurlClient` padrão (curl do sistema,
  sem build scripts) e `ReqwestClient` atrás da feature `reqwest`.
- Camada de fontes (`sources/`): tipos normalizados, trait `ModSource` e
  `FogoSource` (adapta um módulo `.f` à trait).
- Drivers embutidos: `modrinth.f` funcional (`search`, `project`, `versions`,
  `hash_lookup`) e `curseforge.f` (rascunho, API key via env).
- Testes: unidade do interpretador + integração do Modrinth com HTTP falso;
  teste live (`#[ignore]`) via curl.

## Decisões

- **Princípio do projeto:** o driver `.f` **descreve** (dados/planos), o Rust
  **executa** a mecânica estável. Tudo que varia (fontes, loaders, runtimes,
  jogo) é driver por **capacidade** (`source`, `loader`, `runtime`, `game`).
- Transporte padrão via `curl` do sistema: builds com build scripts eram
  bloqueados pelo Smart App Control do Windows (`os error 4551`).
- Fogo: comentários somente `//`; sintaxe tipo Lua (`end`, `nil`, `..`) com
  listas/mapas, índice base 0 e `and`/`or`/`not`.

## Próximo

Fase 1 — vanilla: manifesto da Mojang, instalação e launch offline.
