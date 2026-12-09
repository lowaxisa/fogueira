# AGENTS.md — Fogueira

Guia para agentes/sessões do opencode que forem trabalhar neste repositório.
Leia também [`docs/PLAN.md`](docs/PLAN.md) para o plano completo.

## O que é

**Fogueira** é um launcher de Minecraft em Rust, focado em **contas offline**,
com GUI leve (sem Electron), instâncias, gerenciamento de mods/modpacks/
texturas/shaders, skins e capas. Inspirado no SKLauncher.

## Stack

- **Linguagem:** Rust (edition 2024).
- **GUI:** `iced` 0.13 (declarativa, puro Rust, tema escuro). Features
  `image` (logo procedural) e `tokio` (tick da subscription p/ console).
- **Núcleo sem GUI:** crate `fogueira-core` (testável headless).
- **Rede:** transporte padrão via `curl` do sistema (`http::CurlClient`, sem
  build scripts); `reqwest` bloqueante disponível pela feature `reqwest`.
  Async com `tokio` em fases futuras.
- Config: `serde` + JSON persistido em disco.

## Layout do workspace

```
crates/core/   fogueira-core — lógica de domínio, SEM dependência de GUI
crates/gui/    fogueira — binário do app (iced)
docs/PLAN.md   plano detalhado, arquitetura e roadmap
docs/FOGO.md   especificação da sub-linguagem Fogo (.f) + contrato de fonte
```

Diretório de dados em runtime (por padrão `ProjectDirs`; sobrescreva com
`FOGUEIRA_HOME`): `settings.json`, `accounts.json`, `users/<owner>/instances/`,
`java/`, `libraries/`, `assets/`, `versions/`, `cache/`, `logs/`.

## Comandos

```powershell
cargo check --workspace          # checagem rápida
cargo test --workspace           # testes
cargo run -p fogueira            # abre a GUI
cargo clippy --workspace --all-targets
cargo fmt --all
```

## Convenções

- **Core não depende de GUI.** UI consome `fogueira-core`.
- Identificadores de código em inglês; comentários/docs e UI em português.
- Erros no core: `thiserror` + `Result<T>` de `error.rs`. Sem `panic!` no core.
- Persistência: structs `serde` com `#[serde(default)]` para evoluir formatos.
- Arquivos/estruturas novos seguem o layout planejado em `docs/PLAN.md`.
- **Documentação sempre atualizada:** toda mudança de comportamento, estrutura
  ou contrato deve atualizar, na mesma tarefa, `docs/PLAN.md` (roadmap/layout),
  `docs/FOGO.md` (se envolver drivers/linguagem) e o “Status atual” abaixo.
- Não adicionar Electron/webview. Manter tudo em Rust.
- **Git/commits:** seguir [Conventional Commits](https://www.conventionalcommits.org):
  mensagens em **inglês**, modo imperativo (`feat:`, `fix:`, `docs:`,
  `refactor:`, `test:`, `chore:`), uma mudança lógica por commit.

## ⚠️ Ícone, tema e exe único (GUI)

- **Ícone procedural:** `fire_icon(size)` em `crates/gui/src/main.rs` gera os
  pixels RGBA de uma chama (sem arquivo externo). Usado como ícone da janela
  (`window::icon::from_rgba`) e como logo no cabeçalho (`image::Handle`).
- **Tema:** `iced::Theme::Dark` via `application(...).theme(...)`; estado deve
  implementar `Default`; atualizações periódicas (log do jogo) usam
  `subscription` com `iced::time::every` (`Message::Tick` a cada 250 ms).
- **Exe único/portátil:** ao iniciar fora de uma pasta `fogueira/`, o app cria
  `fogueira/` ao lado do exe (com `users/`, `java/`, `libraries/`, `assets/`,
  `versions/`, `cache/`, `logs/`), copia a si mesmo para lá, reabre a cópia e
  agenda a exclusão do exe original. `FOGUEIRA_NO_PORTABLE=1` desliga isso;
  no core, `Paths::resolve` usa como raiz a pasta do exe quando ela se chama
  `fogueira`.

## Status atual

- **Fase 0 (esqueleto): concluída.** Workspace + core (`paths`, `error`,
  `settings`, `accounts` com UUID offline, `instance`) + GUI mínima compilando.
- **Fogo + driver Modrinth: implementados.** Interpretador tree-walking em
  `crates/core/src/fogo` (lexer, parser, AST, valores, ambiente, stdlib),
  transporte HTTP (`http.rs`) e camada de fontes (`sources/` com `ModSource`,
  `FogoSource`, tipos normalizados). O driver `modrinth.f` roda de verdade
  (`search`, `project`, `versions`, `hash_lookup`); há testes offline com HTTP
  falso. `curseforge.f` também carrega.
- **Fase 1 (vanilla): núcleo implementado.** `minecraft/` com manifesto v2,
  version JSON, instalação idempotente (client jar, libraries, assets com
  SHA-1), `rules`/natives via driver `game` (`mojang.f`), launch
  (classpath/args/spawn) e GUI mínima (instâncias por usuário com configs
  próprias, seletor de versão com busca, editar/excluir por item, Jogar,
  console).
- **Fase 2 (JVM): implementada.** Driver `runtime` Temurin (`.f`), download/
  extração/validação (SHA-256) em `java/manager.rs` e flags de GC estilo
  Aikar's no launch; provedor/override em `settings.json` e por instância.
- **Log de saída (`logging.rs`):** cada execução grava
  `logs/fogueira-<data-hora>.log` na raiz e também acrescenta em
  `logs/fogueira.log` (espelho contínuo do console da GUI; linhas com prefixo
  `ERRO` viram nível ERROR). A instalação emite progresso (libraries/assets)
  no console e no log. Logs têm teto de 50 MB (ao exceder na abertura, tudo é
  limpo). Use `fogueira.log` para depurar.
- Próxima: ver roadmap em `docs/PLAN.md` (Fase 3: loaders).

## Pendências/ambiguidades conhecidas

- **Tudo que varia é driver na sub-linguagem Fogo (`.f`), sem hardcode.**
  Ver [`docs/FOGO.md`](docs/FOGO.md): sintaxe, biblioteca padrão e o **contrato
  por capacidades** (`meta`, `search`, `project`, `versions`, `hash_lookup`,
  `download`, `loader_*`, `runtime_versions`). Drivers embutidos em
  `crates/core/assets/sources/*.f`; usuário adiciona/sobrescreve em
  `<root>/sources/*.f`. Interpretador tree-walking implementado em
  `crates/core/src/fogo`.
- **JVM:** prioridade é **desempenho máximo** (resolvido). Padrão
  Temurin/HotSpot + flags de GC estilo Aikar's; OpenJ9/GraalVM como opção.
- ***Forge* não é repositório de mods:** o driver `curseforge.f` cobre o
  ecossistema Forge (API key via `FOGUEIRA_CURSEFORGE_API_KEY`).
