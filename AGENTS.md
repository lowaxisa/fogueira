# AGENTS.md — Fogueira

Guia rápido para agentes/sessões que trabalham neste repositório.
**Regras de estado (quem pode saber o quê): [`RULES.md`](RULES.md) — ler antes de tudo.**
**Status:** `docs/status/` (fonte única; comece por
[`o-que-funciona.md`](docs/status/o-que-funciona.md)).
**Arquitetura:** `docs/arquitetura/` (comece por
[`visao.md`](docs/arquitetura/visao.md)).
Este arquivo não duplica status — só convenções e armadilhas.

## O que é

**Fogueira** é um launcher de Minecraft em Rust, focado em **contas offline**,
GUI leve (`iced`, sem Electron/webview), instâncias isoladas, mods/texturas/
shaders/modpacks, JVM gerenciada por desempenho. Inspirado no SKLauncher.

## Stack

- **Rust** (edition 2024), workspace em camadas: `fogueira-base` (fundação), `fogueira-fogo` (linguagem), `fogueira-core` (domínio, sem GUI) e `fogueira` (binário iced 0.14).
- **Rede:** `curl` do sistema por padrão (`http::CurlClient`); `reqwest` bloqueante atrás da feature `reqwest`.
- **Config:** `serde` + JSON em disco. Jobs em `std::thread` + `mpsc` (tick em camadas: ver [`docs/arquitetura/concorrencia.md`](docs/arquitetura/concorrencia.md)).

## Layout

```
crates/base/    fundação compartilhada (paths, erros, i18n, HTTP, logging) — ver docs/arquitetura/arvore-de-modulos.md
crates/fogo/    linguagem Fogo (lexer, parser, interpretador, stdlib) — ver docs/arquitetura/arvore-de-modulos.md
crates/core/    núcleo de domínio (testável headless) — ver docs/arquitetura/arvore-de-modulos.md
crates/gui/     casca iced (app/ + ui/) — ver docs/arquitetura/arvore-da-gui.md
docs/status/    estado atual, próximos passos, limitações, marcos (FONTE ÚNICA de status)
docs/arquitetura/ arquitetura fatiada por tema (visão, decisões, módulos, layout, subsistemas, GUI/UX)
docs/FOGO/      linguagem Fogo fatiada por tema (sintaxe, stdlib, contratos, implementação...)
docs/linguagens/ idiomas humanos: suporte e cuidados
docs/build/     build.ps1: argumentos, pré-requisitos, pipeline, saídas e release
docs/SESSIONS/  histórico por sessão de trabalho (não é fonte de status)
```

Raiz de dados e layout em disco:
[`docs/arquitetura/layout-de-dados.md`](docs/arquitetura/layout-de-dados.md) (dono
único da precedência `FOGUEIRA_HOME`/portátil/`ProjectDirs`).

## Comandos

```powershell
cargo check --workspace
cargo test --workspace
cargo run -p fogueira
cargo clippy --workspace --all-targets
cargo fmt --all
.\build.ps1 -Release   # compila tudo e monta dist/release-v<versao>/
```

Build: [`argumentos.md`](docs/build/argumentos.md),
[`pipeline.md`](docs/build/pipeline.md), [`saidas.md`](docs/build/saidas.md) e
[`release.md`](docs/build/release.md).

## Invariantes (não violar)

- **O driver `.f` descreve, o Rust executa.** Tudo que varia (fontes,
  loaders, runtimes, jogo) é driver Fogo por **capacidade**; o núcleo só
  conhece a API genérica de cada capacidade (`meta` + funções do contrato)
  e tipos/planos normalizados. **Proibido** ramificar no Rust por nome de
  driver/fonte/loader — ids vêm dos dados (`meta()`/registro).
  Exceção consciente: nomes de *formatos públicos* em disco
  (`fabric.mod.json`, `mods.toml`, `pack.mcmeta`, `modrinth.index.json`,
  coordenadas Maven) são specs de arquivo, não lógica de driver.
- **Nunca migração integrada ao núcleo:** migração é rotina em driver `.f`
  da categoria `root`; o núcleo só expõe o mecanismo genérico. Regras de
  root, registro, `module` e namespaces por capacidade: [`RULES.md`](RULES.md)
  (dono único).
- **Nada vem embutido no runtime — tudo padrão é semeado no boot:** drivers
  (`.f`, em `drivers/`) e idiomas (JSONs) são escritos na pasta de dados na
  primeira execução (`assets/drivers/` → `drivers/{find,load,root,misc}/`,
  `assets/languages/` → `languages/`), **só onde
  faltarem** (Configurações pode forçar a recriação dos drivers padrão);
  depois disso tudo é lido do disco. Exceção consciente: o idioma padrão
  **embutido** (sempre selecionado pelo `meta.default`, nunca por nome) é
  fallback quando a resolução em disco via `tr_default` falha por caminhos
  irresolvíveis **ou** quando nenhum `meta.default` é descoberto em disco;
  o caminho normal são os JSONs semeados em `languages/`. Configurações são **por usuário**
  (`users/<owner>/settings.json`) e não são semeadas. A tabela de seed em
  `drivers/seed.rs` é só empacotamento — nenhuma lógica depende dos nomes dela.
- **Core sem GUI**, sem `panic!` em caminho de dados; erros tipados com
  `Display`/`Error` manuais localizados via `languages::Text` (sem
  dependência `thiserror`) + `Result` de `error.rs`. Identificadores em inglês; comentários/docs em
  português. Persistência `serde` com `#[serde(default)]`.
- **i18n:** nenhuma string de UI nem de progresso do núcleo hardcoded
  solta — sempre via variantes de `languages::Text` (enum por local de uso)
  convertidas em runtime dos `languages/*.json` **em disco**, descobertos
  pelo `meta` de cada arquivo (`id`/`name`/`default`/`aliases`): o núcleo
  **não conhece nenhum idioma pelo nome** (igual aos drivers — soltar um
  JSON novo em `languages/` basta, sem recompilar). Idioma padrão (sem
  settings do usuário): o descoberto com `meta.default`. Lista e cuidados:
  [`docs/linguagens/`](docs/linguagens/linguagens_suportadas.md).
- **Sem godfiles:** responsabilidade única por arquivo e teto de
  600 linhas de produção (regra completa no `RULES.md` → "Código
  limpo e modular no Rust"; árvores em `docs/arquitetura/`).

## Documentação

- **Tudo documentado, sempre** (regra no `RULES.md`): mudou qualquer
  coisa → doc competente atualizada **na mesma tarefa**. Doc
  desatualizada = tarefa incompleta. O `RULES.md` só tem regras —
  documentação de projeto nunca mora lá.
- Mapa de donos — **um fato, um arquivo dono; outros só linkam, nunca
  repetem**:
  regra de estado → `RULES.md` (só regras de estado, sem doc de projeto);
  convenção/armadilha → este arquivo (`AGENTS.md`, só convenções +
  armadilhas p/ agentes);
  estado atual e próximos passos **somente** → `docs/status/` (fonte
  única de status: o que funciona, próximos passos, limitações, marcos);
  arquitetura **somente** (visão/objetivos, decisões técnicas, JVM,
  árvore de módulos, layout em disco, subsistemas de mecânica estável,
  GUI/UX, dependências — sem status/histórico) → `docs/arquitetura/`;
  linguagem Fogo/contratos → `docs/FOGO/` (dono **único** dos
  contratos/capacidades; subsistema que migrar p/ arquitetura resume em
  tabela curta + link, contrato duplicado é proibido);
  `.f` shipped → comentário no topo + `docs/FOGO/contratos/`;
  idiomas humanos (lista/suporte/cuidados) → `docs/linguagens/*.md`;
  build (`build.ps1`) → `docs/build/*.md`;
  texto novo → `languages::Text` + os 9 JSONs;
  histórico → `docs/SESSIONS/` (convenções em `convencoes.md`, nunca
  fonte de status).
- Mudou comportamento/estrutura/contrato → na **mesma tarefa**: atualizar
  o dono competente (`docs/status/` se for status, `docs/arquitetura/` se
  for arquitetura/mecânica), `docs/FOGO/` (se envolver
  drivers/linguagem) e registrar a sessão em `docs/SESSIONS/`.
- Não duplicar status entre arquivos: STATUS manda; sessões são histórico.

## ⚠️ GUI: ícone, tema e exe único

- **Ícone procedural:** `fire_icon(size)` em `crates/gui/src/main.rs` gera os
  pixels RGBA da chama (ícone da janela + logo). Sem arquivo externo.
- **Marca:** o literal `Fogueira` no título da janela e no logo é nome
  próprio da marca — exceção consciente à regra de não hardcodar strings
  (não é texto traduzível).
- **Fontes embutidas:** Noto subsetadas (OFL-1.1) em `crates/gui/assets/fonts/`
  + `OFL.txt` (Sans, Naskh Arabic, Sans JP, Sans SC completo p/ Han
  comum e Sans Symbols 2 p/ `▶`/`▢`/`❐`/`▾`), registradas com
  `.font()`/`.default_font("Noto Sans")` — nunca depender da fonte de
  sistema p/ árabe/CJK/cirílico (o fallback estourava a cache de glifos
  do cosmic-text). Texto dinâmico (Modrinth/console/nomes) passa por
  `ui::safe_text` (ranges dos subsets) antes de renderizar.
- **Tema:** `iced::Theme::Dark`; estado implementa `Default`; tick em
  camadas (nunca `none`): ver
  [`docs/arquitetura/concorrencia.md`](docs/arquitetura/concorrencia.md).
- **Exe único/portátil:** fora de uma pasta `fogueira/`, o app cria
  `fogueira/` ao lado do exe (com `users/`, `java/`, `libraries/`, `assets/`,
  `versions/`, `cache/`, `logs/`, pastas de drivers/idiomas), copia a si
  mesmo, reabre a cópia e agenda a exclusão do original.
  `FOGUEIRA_NO_PORTABLE=1` desliga.

## Git

Conventional Commits em **inglês**, imperativo, uma mudança lógica por commit
(`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`).

## Status e próximos passos

Ver `docs/status/` — fonte única de status, roadmap e limitações
conhecidas. Para retomar: comandos acima (§Comandos), árvores em
`docs/arquitetura/`, contratos em `docs/FOGO/contratos/`.

## Pendências conhecidas

- Tudo que varia é driver Fogo (`.f`) — ver [`docs/FOGO/visao-geral.md`](docs/FOGO/visao-geral.md).
  Usuário adiciona/sobrescreve em `<root>/drivers/find/*.f` (e irmãos).
- **JVM:** decisão em `docs/arquitetura/jvm.md`; mecanismo, flags e
  `java_args` em `docs/FOGO/contratos/runtime.md`.
