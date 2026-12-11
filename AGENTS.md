# AGENTS.md — Fogueira

Guia rápido para agentes/sessões que trabalham neste repositório.
**Regras de estado (quem pode saber o quê): [`RULES.md`](RULES.md) — ler antes de tudo.**
**Status:** [`docs/STATUS.md`](docs/STATUS.md) (fonte única).
**Arquitetura:** [`docs/ARCH.md`](docs/ARCH.md). [`docs/PLAN.md`](docs/PLAN.md) é só índice.
Este arquivo não duplica status — só convenções e armadilhas.

## O que é

**Fogueira** é um launcher de Minecraft em Rust, focado em **contas offline**,
GUI leve (`iced`, sem Electron/webview), instâncias isoladas, mods/texturas/
shaders/modpacks, JVM gerenciada por desempenho. Inspirado no SKLauncher.

## Stack

- **Rust** (edition 2024), workspace com `fogueira-core` (sem GUI) + `fogueira` (binário iced 0.14).
- **Rede:** `curl` do sistema por padrão (`http::CurlClient`); `reqwest` bloqueante atrás da feature `reqwest`.
- **Config:** `serde` + JSON em disco. Jobs em `std::thread` + `mpsc` (tick da GUI em camadas: 250 ms com job ativo, 1000 ms ocioso).

## Layout

```
crates/base/    fundação compartilhada (paths, erros, i18n, HTTP, logging) — ver ARCH §3.2
crates/fogo/    linguagem Fogo (lexer, parser, interpretador, stdlib) — ver ARCH §3.2
crates/core/    núcleo de domínio (testável headless) — ver ARCH §3.2
crates/gui/     casca iced (app/ + ui/) — ver ARCH §3.3
docs/PLAN.md    índice curto de documentos (sem conteúdo substantivo)
docs/STATUS.md  estado atual, próximos passos, limitações, marcos (FONTE ÚNICA de status)
docs/ARCH.md    arquitetura: visão, decisões, JVM, módulos, layout, subsistemas, GUI/UX, dependências
docs/FOGO.md    índice da linguagem Fogo → detalhes em docs/FOGO/*.md
docs/SESSIONS/   histórico por sessão de trabalho (não é fonte de status)
```

Raiz de dados em runtime: `FOGUEIRA_HOME`, senão a pasta `fogueira/` do exe
(portátil), senão `ProjectDirs`. Contém `accounts.json`,
`users/<owner>/settings.json` (configurações por usuário) e
`instances/<nome>/` (global na raiz; a GUI filtra pelo `owner` do
`instance.json`), `java/`, `libraries/`, `assets/`, `versions/`, `cache/`,
`logs/` e as pastas semeadas no boot
(`drivers/{find,load,root,misc}/`, `languages/`).

## Comandos

```powershell
cargo check --workspace
cargo test --workspace
cargo run -p fogueira
cargo clippy --workspace --all-targets
cargo fmt --all
```

## Invariantes (não violar)

- **O driver `.f` descreve, o Rust executa.** Tudo que varia (fontes,
  loaders, runtimes, jogo) é driver Fogo por **capacidade**; o núcleo só
  conhece a API genérica de cada capacidade (`meta` + funções do contrato)
  e tipos/planos normalizados. **Proibido** ramificar no Rust por nome de
  driver/fonte/loader — ids vêm dos dados (`meta()`/registro).
  Exceção consciente: nomes de *formatos públicos* em disco
  (`fabric.mod.json`, `mods.toml`, `pack.mcmeta`, `modrinth.index.json`,
  coordenadas Maven) são specs de arquivo, não lógica de driver.
- **Nunca migração integrada ao núcleo:** proibido embutir no Rust
  qualquer sistema de migração/upgrade de formato (ex.: reescrever
  arquivo antigo com campo novo). Migração é serviço em **driver `.f`**
  da categoria `root` (`drivers/root/`: `start_on_boot` roda em todo
  boot; `is_routine` liga o timer de `routine` a cada
  `routine_sleep_time`), usando a super API do Fogo (`fs` escopada à
  raiz de dados, `process`, `http.download`). Só é aceito como root
  quem está na pasta `drivers/root/` **e** declara `root` nas
  `capabilities` do `meta` (só ele usa a super API). O núcleo expõe só o mecanismo genérico (registro da
  categoria + chamadas `start_on_boot`/`routine` + stdlib); a regra
  da migração vive no `.f`, e arquivo problemático é pulado com log.
  Exportar/chamar função no registro é **builtin direto**
  (`function_export`/`function_call`, de todos, sem capacidade —
  qualquer pasta, inclusive `misc/`). Namespaces são por
  capacidade, presence-gated e resolvidos do `meta()` por tabela
  única capacidade→namespace (várias capacidades somam por
  união): `network` → `http`/`archive`,
  `root` → `fs`/`process`/`http.download`/`path` (só em `root/`),
  `runtime` → `fs` read-only de `java/` + `path`; builtins puros
  são de todos. Não existem namespaces `register` nem `core`. A capacidade
  **`module`** não libera namespace: marca lib/módulo fora do
  domínio — `misc/` ganha `module` automaticamente no loader
  (única exceção por pasta) e a seleção de domínio filtra
  `c != "module"` genericamente.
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
  `drivers.rs` é só empacotamento — nenhuma lógica depende dos nomes dela.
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
  settings do usuário): o descoberto com `meta.default`.
- **Sem godfiles:** responsabilidade única por arquivo e teto de
  600 linhas de produção (regra completa no `RULES.md` → "Código
  limpo e modular no Rust"; árvores em ARCH §3.2/§3.3).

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
  estado atual e próximos passos **somente** (o que já funciona,
  próximos passos, limitações conhecidas, marcos de release: 0.1.0,
  `v1` retroativa, preparação 2.0.0) → `docs/STATUS.md` (fonte única de
  status);
  arquitetura **somente** (visão/objetivos, decisões técnicas, JVM,
  árvore de módulos, layout em disco, subsistemas de mecânica estável,
  GUI/UX, dependências — sem status/histórico) → `docs/ARCH.md`;
  `docs/PLAN.md` = índice curto (título, propósito, tabela de donos,
  marcas v1/v2, ponteiro p/ retomar aqui — sem conteúdo substantivo);
  linguagem Fogo/contratos → `docs/FOGO*` (dono **único** dos
  contratos/capacidades; subsistema que migrar p/ ARCH resume em
  tabela curta + link, contrato duplicado é proibido);
  `.f` shipped → comentário no topo + `docs/FOGO/contratos.md`;
  texto novo → `languages::Text` + os 9 JSONs;
  histórico → `docs/SESSIONS/` (+ índice no README da pasta, nunca
  fonte de status).
- Mudou comportamento/estrutura/contrato → na **mesma tarefa**: atualizar
  o dono competente (`docs/STATUS.md` se for status, `docs/ARCH.md` se
  for arquitetura/mecânica), `docs/FOGO/*` (se envolver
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
- **Tema:** `iced::Theme::Dark`; estado implementa `Default`; atualizações
  periódicas via `subscription` + `iced::time::every` (`Message::Tick` em
  camadas: 250 ms com job ativo, 1000 ms ocioso — nunca `none`, p/ as
  rotinas `root` continuarem disparando).
- **Exe único/portátil:** fora de uma pasta `fogueira/`, o app cria
  `fogueira/` ao lado do exe (com `users/`, `java/`, `libraries/`, `assets/`,
  `versions/`, `cache/`, `logs/`, pastas de drivers/idiomas), copia a si
  mesmo, reabre a cópia e agenda a exclusão do original.
  `FOGUEIRA_NO_PORTABLE=1` desliga.

## Git

Conventional Commits em **inglês**, imperativo, uma mudança lógica por commit
(`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`).

## Status e próximos passos

Ver [`docs/STATUS.md`](docs/STATUS.md) — fonte única de status, roadmap
e limitações conhecidas. Para retomar: comandos acima (§Comandos),
árvores em ARCH §3.2/§3.3, contratos em `docs/FOGO/contratos.md`.

## Pendências conhecidas

- Tudo que varia é driver Fogo (`.f`) — ver [`docs/FOGO.md`](docs/FOGO.md).
  Usuário adiciona/sobrescreve em `<root>/drivers/find/*.f` (e irmãos).
- **JVM:** ver ARCH §2.2 — desempenho via driver de runtime
  (Temurin/HotSpot + flags estilo Aikar's literais em `runtime_flags`, heap
  incluso) e `java_args` por instância aplicados depois; **nenhum**
  argumento Java mora no Rust.
