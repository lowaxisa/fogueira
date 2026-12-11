# Fogueira — Plano do Projeto

> Documento de referência para desenvolvimento em múltiplas sessões.
> Última atualização: 2026-12-10 (**preparação da v2 (2.0.0)** — marco
> único v1/v2/v3…, `v1` retroativo na release 0.1.0; release 0.1.0 +
> correções: exclusões com confirmação; botão Atualizar só quando há
> versão nova — checagem ao montar a lista de conteúdo; **sem Jogar
> seguro** (removido); nenhum argumento Java no Rust — heap/flags
> literais do driver (`runtime_flags`) + argumentos editáveis por
> instância, sem campo de memória; pasta do usuário pelo **nome literal**
> e UUID de jogador v4 por padrão, regenerável em v3/v4 ou personalizado
> na subpágina Editar da Conta; drivers unificados em `drivers/` na raiz
> e no core, sem campo `api` no `meta()`; configurações **por usuário**;
> paginação no Explorar; rodapé de 1 linha; `build.ps1` multiplataforma
> (Windows+Linux x86_64, ícone `fire_icon` embutido no exe) regenerando
> sempre o `LICENSES.md`; **UUID nunca logado** (console/log mostram só o
> tipo gerado, e o comando de lançamento tem o valor mascarado); páginas
> por usuário sem conta ativa cobertas por janela escura — Instâncias/
> Configurações pedem só o usuário, Home/Conteúdo/Explorar pedem **usuário +
> instância**; **9 idiomas** shipped (EN, pt-BR, ES, DE, FR, RU, JA, ZH simplificado,
> AR) **descobertos pelo `meta`** dos JSONs em disco (o núcleo não conhece
> nenhum) com **reescrita forçada** dos JSONs padrão em Configurações;
> categoria **`root`** (serviço de background em `drivers/root/`:
> `boot.f` em todo boot — onde mora migração de formato, **nunca no
> núcleo** — e `routine.f` periódico por `routine_sleep_time`, com
> `register.function_call`/`fs`; exportar pro registro é a
> capacidade **`register`**); `mojang.f` cobrindo todas as eras de
> argumentos (rd → 26.x). Fase **pré-lançamento — polimento, refatoração
> e adição** para a v2; Home com Jogar/Parar exclusivos (Jogar
> some ao apertar, Parar só durante instalação/jogo); janela **sem
> decorações do SO** — minimizar/maximizar/fechar são botões do header
> (arrastar pela barra do topo inteira; **F11** entra/sai da tela cheia,
> que esconde os botões da janela); endurecimento de paths (guarda no
> `delete_user`, `safe_join` em planos de loader/libraries do jogo e
> `version_id`/`index.id` sanitizados) e guarda no `neoforge.f`. Histórico
> detalhado em `docs/SESSIONS/`; o roadmap antigo por fases foi removido
> — ver §8).
>
> **Fonte única de status/roadmap/arquitetura.** O `AGENTS.md` só aponta
> para cá; histórico narrado fica em `docs/SESSIONS/`.

## 1. Visão

**Fogueira** é um launcher de Minecraft escrito em **Rust**, com GUI nativa
leve (sem Electron/webview), voltado para **contas offline** (cracked), com
foco em:

- Gerenciamento de **instâncias** isoladas (versão + loader + mods + mundo).
- **Mods, modpacks, resource packs (texturas) e shaders**: buscar, instalar,
  atualizar, excluir, desativar.
- **Download automático da JVM** mais adequada e **performática** para cada versão.
- Inspiração de UX no **SKLauncher**.

### Objetivos

1. Simples de usar, leve e rápido de abrir.
2. Tudo em Rust; um único binário (com GUI opcional via features).
3. Núcleo de domínio testável sem GUI (headless).
4. Baixar apenas arquivos oficiais (Mojang/piston) e de fontes públicas
   (Modrinth). Nunca redistribuir o jogo.

### Não-objetivos (por agora)

- Contas Microsoft/online e Realms (arquitetura deve permitir no futuro).
- Servidores multiplayer próprios.
- Suporte a macOS diferencial (código deve compilar, foco Windows/Linux).

## 2. Decisões técnicas

| Área        | Escolha                          | Motivo |
|-------------|----------------------------------|--------|
| Linguagem   | Rust 2024                        | Segurança, performance, binário único. |
| GUI         | `iced` 0.14                      | Declarativa, puro Rust, tema escuro, sem webview. |
| Async       | `std::thread` + `mpsc`           | Jobs/downloads na GUI e no núcleo; o Fogo é `Rc` (não-`Send`). |
| HTTP        | `curl` do sistema; `reqwest` opcional | Sem build scripts por padrão; TLS do SO. |
| JSON        | `serde`/`serde_json`             | Manifestos e configs. |
| Drivers     | **Fogo** (`.f`, ver `docs/FOGO.md`) | Todo o que varia (fontes, loaders, runtimes) é descrito em linguagem própria; o Rust executa o que não muda. |
| Arquivos    | `zip`, `tar`, `flate2`           | Jars, modpacks `.mrpack`, JVM `.zip`. |
| Hash        | `sha1`, `sha2`                   | Verificação de downloads (Mojang usa SHA-1). |
| Erros       | tipados manuais no core (`Display`/`Error` via `languages::Text`, sem `thiserror`) | Erros localizados do domínio. |
| Logs        | `tracing` + `tracing-subscriber` | Diagnóstico e console do jogo. |
| Datas dirs  | `directories`                    | `ProjectDirs` por SO + `FOGUEIRA_HOME`. |

### 2.1 Por que iced?

- Compila para desktop nativo, sem runtime web nem build scripts.
- Declarativa (Elm-like) com tema escuro pronto; fácil de exibir progresso,
  listas, imagens (logo procedural) e console com tick periódico.

### 2.2 JVM: prioridade em desempenho

O objetivo é **o maior desempenho possível**, não o menor consumo/download.
Decisão: **abstrair um provedor de JVM** (para permitir escolha/experimentos),
com padrão voltado a performance:

- **Eclipse Temurin (HotSpot/OpenJDK):** padrão recomendado — JIT maduro,
  melhor *throughput* e compatibilidade ampla.
- **GraalVM CE (HotSpot):** opcional para quem quer JIT otimizado;
  validar compatibilidade por versão de MC (proposta, **não shipped** —
  só viraria via driver `.f` novo).
- **OpenJ9 (Semeru):** possível para quem prioriza RAM, mas **não** é o
  padrão (throughput menor) nem shipped hoje (idem: driver `.f` novo).
- **jlink:** é sobre **tamanho**, não desempenho; fora do escopo por ora.

Além da distribuição, o desempenho depende das flags da JVM. Quem declara
a política de flags (estilo **Aikar's flags**, em função da memória
alocada) é o **driver de runtime** (`runtime_flags` — o núcleo Rust não
fixa nenhuma flag); o usuário pode adicionar argumentos próprios por
instância (`java_args` na edição da instância), aplicados depois:

- GC padrão: **G1GC** com `MaxGCPauseMillis`, `G1NewSizePercent`, etc.
- `-Xms` = `-Xmx` (evita resize), ajustado à RAM da máquina.
- Aplicar apenas em Java ≥ 8/17 conforme aplicável; validar por versão.

A versão principal de Java **não** é fixa: usa-se `javaVersion.majorVersion`
do JSON de versão do Minecraft (fonte de verdade). Mapa aproximado:

| Versões do MC      | Java |
|--------------------|------|
| ≤ 1.16.5           | 8    |
| 1.17.x             | 16   |
| 1.18 – 1.20.4      | 17   |
| 1.20.5 – 1.21.x    | 21   |
| versões futuras    | ler do manifesto |

Provedores/endpoints sugeridos:

- Adoptium: `https://api.adoptium.net/v3/assets/latest/{feature}/{impl}?...`
  (`impl` = `hotspot` ou `openj9`).
- Azul Zulu: `https://api.azul.com/metadata/v1/zulu/packages/?java_version=...`.

## 3. Arquitetura

### 3.1 Workspace

```
fogueira/
├── Cargo.toml                workspace
├── AGENTS.md                 guia rápido (auto-carregado pelo opencode)
├── docs/PLAN.md              este documento
├── crates/
│   ├── core/                 fogueira-core (lib, sem GUI)
│   └── gui/                  fogueira (bin, iced)
└── target/
```

O core é uma biblioteca pura. A GUI é uma casca fina que envia comandos e
recebe eventos do core. Uma futura CLI poderá reutilizar o core.

### 3.2 Árvore de módulos (`crates/core/src` + `crates/core/assets/` fora de `src/`) — estado atual

```
lib.rs
error.rs                 # FogueiraError + Result
paths.rs                 # layout de diretórios (raiz portátil/ProjectDirs/FOGUEIRA_HOME)
boot.rs                  # ensure_defaults: semeia drivers+idiomas (só onde faltam) e roda as rotinas de boot
settings.rs              # preferências por usuário (users/<username>/settings.json)
accounts.rs              # contas offline; pasta pelo nome literal, player_uuid v4 padrão (v3/v4/custom na edição)
instance.rs              # Instance (folder é a identidade; sem id/UUID) + LoaderRef opaca (kind:version)
logging.rs               # logs/fogueira-<sessão>.log + espelho fogueira.log (32 arqs/10 MB; BufWriter 64 KiB, flush a cada 64 linhas ou em ERROR)
util.rs                  # filter_version_ids (busca por trecho)
drivers.rs               # DriverRegistry genérico (só lê do disco) + tabela de seed/recriação do boot
  tests.rs                 # (drivers/) testes de gating de capacidades e registro
languages.rs             # Language (struct do meta dos JSONs em disco, sem nenhum idioma conhecido)/Text -> mapa
  text.rs                # enum Text (variantes por local de uso) + key()
  text_from.rs           # from_key(): chave do JSON -> variante
http/
  mod.rs                 # trait HttpClient + helpers (get_text, sha1/sha256, download_file)
  curl.rs                # CurlClient (padrão; curl do sistema via arquivos temp)
  reqwest.rs             # ReqwestClient (feature `reqwest`)
fogo/                    # sub-linguagem Fogo (ver docs/FOGO.md)
  mod.rs                 # FogoModule: carregar .f e chamar funções do contrato
  lexer.rs               # tokens + linha/coluna (tolera BOM)
  ast.rs                 # nós de expressão/statement
  parser.rs              # recursive descent + precedência
  value.rs               # Value, truthiness, igualdade, conversões
  interp.rs              # avaliador tree-walking + escopos + limites
  stdlib.rs              # builtins puros + namespaces por capacidade (register/http/archive)
  fs_api.rs              # namespace fs escopado (root gravável / runtime read-only)
  super_api.rs           # process.spawn/kill/wait + http.download (só root aceito)
  error.rs               # FogoError com posição
sources/
  mod.rs                 # tipos normalizados + trait ModSource + ContentKind
  runtime.rs             # FogoSource: adapta driver `source` ao trait
minecraft/
  mod.rs                 # declarações do módulo minecraft
  game.rs                # FogoGame (capacidade `game`) -> GamePlan
  install.rs             # executa plano: client/libraries/assets/natives (SHA-1, paralelo)
  launch.rs              # classpath/args/spawn com streaming
java/
  mod.rs                 # declarações do módulo java
  runtime.rs             # FogoRuntime (capacidade `runtime`) -> candidatos + flags
  manager.rs             # selecionar/baixar/extrair/validar JVM (SHA-256); flags vêm do driver
loaders/
  mod.rs                 # FogoLoader (capacidade `loader`) -> LoaderPlan, ContentPaths
  plan.rs                # executor: libraries/files/processors (client), merge no launch
content/
  mod.rs                 # install_content_file + install_modpack (.mrpack)
  metadata.rs            # metadados de formatos públicos (fabric/quilt/mods.toml/pack.mcmeta)
  scan.rs                # varrer diretórios da instância
  index.rs               # .fogueira-content.json (proveniência)
  manage.rs              # toggle (.disabled) / excluir
  version_range.rs       # faixas estilo Maven
../assets/               # crates/core/assets/ (fora de src/) — defaults SOMENTE p/ o boot semear em disco
  drivers/find/          # mojang.f, temurin.f, modrinth.f
  drivers/load/          # vanilla.f, fabric.f, quilt.f, forge.f, neoforge.f, generic_runner.f
  drivers/root/          # boot.f, routine.f, utils.f
  languages/*.json       # 9 idiomas (english é o meta.default)
# runtime (não shipped): <raiz>/drivers/misc/ criada vazia no boot — libs do usuário, ganham `module` no loader
```

Futuro (não implementado): `auth/` online — ver roadmap.

### 3.3 Árvore da GUI (`crates/gui/src`) — estado atual

```
main.rs                  # bootstrap iced, ícone procedural, exe único/portátil
app/
  mod.rs                 # App, Page, Message, Default, helpers (log/tr/say), subscription
  manage.rs              # contas (criar/ativar/excluir) + instância (salvar/excluir)
  play.rs                # pipeline Jogar em thread + dreno do console
  fetch.rs               # jobs de listas/busca (versões do jogo/loader, search c/ paginação, versões do projeto)
  content_jobs.rs        # jobs de conteúdo (instalar .mrpack/arquivo, scan, atualizar)
  update.rs              # update() — roteamento de mensagens
  view.rs                # view() — header, navegação lateral, rodapé
ui/
  home.rs                # conta/instância ativa, Jogar / Parar
  instances.rs           # criar/listar/editar instância (+ seletores)
  account.rs             # contas offline (UUID: toggle, regenerar, personalizar)
  settings.rs            # idioma (seletor), provedor Java, recriar drivers/idiomas padrão
  explore.rs             # fontes/tipos do registro, busca, versões, instalar
  content.rs             # conteúdo instalado: ativar/desativar, atualizar, excluir
  console.rs             # console + arquivo de log (limpar / abrir pasta)
  confirm.rs             # confirmação de exclusão (conta, instância, conteúdo)
  version_picker.rs      # escolher versão do jogo (busca ao digitar)
  loader_picker.rs       # escolher versão do loader (drivers do registro)
  language_picker.rs     # escolher idioma (aplicação imediata ao clicar)
  about.rs               # versão do app + licenças de terceiros (LICENSES.md)
  mod.rs                 # declarações dos módulos de UI + helpers (section)
```

Jobs de rede/disco rodam em `std::thread` + `std::sync::mpsc`; a UI drena os
canais no `Tick` (250 ms) da subscription. Nada de `tokio` na GUI por ora —
o interpretador Fogo é `Rc` (não-`Send`), então cada job monta seu registro.

### 3.4 Modelo de concorrência

- **UI (iced):** thread principal; re-renderiza por mensagens/tick em dois
  ritmos — 250 ms com job ativo ou console pendente, 1000 ms ocioso
  (nunca `none`: as rotinas `root` seguem disparando no tick).
- **Jobs:** `std::thread` + `std::sync::mpsc` por operação (instalar, buscar,
  escanear...) — o Fogo é `Rc` (não-`Send`), então cada job monta seu
  `DriverRegistry`. Paralelismo interno de downloads usa `thread::scope`.
- **Comunicação:** canais `std::sync::mpsc` (`InstallEvent`/`ContentEvent`,
  receivers vários) drenados a cada `Tick`; o núcleo recebe progresso como
  `Fn(String)` já traduzido. O `pump_console` processa no máximo 500 linhas
  do console por tick e enfileira o excedente (`pending_console_lines`) para
  os ticks seguintes.

## 4. Layout de dados em disco

Raiz (portátil padrão): pasta `fogueira/` ao lado do exe — tudo fica nela,
inclusive o temp HTTP (`cache/http-tmp`); nenhum caminho absoluto é
persistido por padrão. Fora do modo portátil (`FOGUEIRA_NO_PORTABLE=1`,
modo dev): `FOGUEIRA_HOME` ou `ProjectDirs`
(Windows: `%APPDATA%\Fogueira\...`).

```
<root>/
  accounts.json
  users/<owner>/         # escopo por usuário (nome literal)
    settings.json        # preferências DESTE usuário (isoladas por conta)
  instances/<nome>/        # pasta global das instâncias (slug do nome); é o game dir — a GUI filtra pelo `owner` do instance.json
    instance.json          # Instance (dono, versão, loader, configs próprias)
    mods/
    resourcepacks/
    shaderpacks/
    config/
    saves/
    logs/
    .fogueira-content.json # índice de proveniência (opcional por instância)
    versions/<id>/         # plano + client jar DESTA instância
  java/<major>/<distro>/   # JVMs baixadas
  libraries/               # layout Maven deduplicado
  assets/
    indexes/<id>.json
    objects/<2hex>/<hash>
  versions/<id>/           # cache global de versões vanilla (máx. 3 recentes)
  cache/                   # downloads temporários/metadados
  logs/
  drivers/               # todos os drivers .f (semeados no boot)
    find/                #   quem busca e baixa (jogo, JVMs, conteúdo)
    load/                #   quem planeja/carrega (init vanilla/loaders, flags JVM)
    root/                #   super API (fs/process/download, start_on_boot/is_routine)
    misc/                #   código qualquer/lib (ganha `module` no loader; fora do domínio)
  languages/             # idiomas da UI (english.json padrão, pt-BR, ...)
```

## 5. Subsistemas

### 5.1 Contas offline (FEITO parcial)

- Nome 3–16 chars `[A-Za-z0-9_]`, **único** entre as contas (sem distinguir
  caixa — é a chave das pastas, duplicado é recusado).
- Pasta/settings usam o **nome literal**: `users/<username>/settings.json`
  (configurações por usuário). As instâncias vivem **globais** em
  `instances/<nome>/`, filtradas pela GUI pelo `owner` do `instance.json`.
  O UUID é só para o jogo/autenticação (ex.: servidor offline que usa o
  UUID como identidade do jogador).
- `player_uuid` (o `--uuid` do launch): **padrão v4** aleatório na criação;
  na subpágina de edição da conta dá para **regenerar em v3** (determinístico
  `OfflinePlayer:<nome>`, o clássico offline) **ou v4**, ou **definir um
  personalizado** (ex.: reusar o UUID de outra instalação/conta). O campo
  `uuid_kind` registra como o atual foi gerado. Contas antigas sem
  `player_uuid` usam o próprio `id` interno legado.
- No launch: `--username`, `--uuid` (com hífens), `--accessToken` (valor
  offline estável), `--userType legacy`, `--userProperties {}`.
- Persistência: `accounts.json` com conta ativa.

### 5.2 Versões e instalação vanilla

O driver `game` (`mojang.f`, capacidade `game`) sabe buscar manifesto/JSON da
versão, filtrar `rules` e devolver um **plano normalizado** (`game_plan`); o
núcleo executa as etapas abaixo (download, hash, extração, launch).

1. `GET https://piston-meta.mojang.com/mc/game/version_manifest_v2.json` →
   lista de versões + URL do JSON de cada uma (cachear por ETag/SHA-1).
2. Baixar o **JSON da versão** (`versions/<id>/<id>.json`) com:
   `downloads.client` (jar + sha1 + size), `assetIndex`, `libraries`,
   `mainClass`, `arguments` (jvm/game), `javaVersion.majorVersion`,
   `complianceLevel`.
3. **Libraries:** avaliar `rules` (os/arch/features). Cada lib tem
   `downloads.artifact` (path Maven + URL + sha1). Natives: zips com
   `classifiers`/`natives` a extrair.
4. **Assets:** baixar `assetIndex.url`; para cada objeto, se ausente baixar
   de `https://resources.download.minecraft.net/<2primeiros>/<hash>` e
   verificar SHA-1. Layout `assets/objects/<2hex>/<hash>`.
5. **Client jar** no cache global (`versions/<id>/`, máx. 3 versões — as
   antigas são expulsas) e **copiado para dentro da instância**
   (`instances/<nome>/versions/<id>/<id>.jar`, plano
   `<id>.json` idem); libraries/assets continuam caches compartilhados.
6. Verificação por SHA-1 e tamanho; pular o que já existe e está válido.
7. Progresso agregado (bytes baixados / total, itens concluídos).

Observação: downloads idempotentes e retomáveis; usar `cache/` para `.part`.

### 5.3 Launch vanilla

1. Garantir versão instalada + JVM + (loader, se houver).
2. **Classpath:** libs aplicáveis (paths Maven) + client jar. No Windows,
   separador `;` (else `:`).
3. **Natives:** extrair para `instances/<nome>/natives/` (o game dir é a
   própria pasta da instância) e passar `-Djava.library.path=...`.
4. **JVM args:** `arguments.jvm` dos planos (resolver rules e placeholders) +
   flags **literais** do driver de runtime (`runtime_flags`, heap incluso —
   nenhum argumento Java mora no Rust, nem por memória) + argumentos Java
   editáveis da instância +
   `-Djava.library.path`/`-cp`/`-Dminecraft.launcher.*` conforme venham nos
   version JSONs via drivers (`version`, `brand`).
5. **Game args:** `arguments.game` substituindo:
   `${auth_player_name}`, `${version_name}`, `${game_directory}`,
   `${assets_root}`, `${assets_index_name}`, `${auth_uuid}`,
   `${auth_access_token}`, `${user_type}`, `${version_type}`,
   `${clientid}`, `${auth_xuid}`, mais `--width`, `--height`.
6. **Spawn:** `std::process::Command` (+ threads para stdio), capturar
   stdout/stderr e emendar no console da UI (streaming). Registrar código
   de saída.
7. Suportar `--versionType` e conta offline corretamente (legacy).

### 5.4 Loaders (drivers `loader` via Fogo)

Loaders são **drivers Fogo** (capacidade `loader`) que devolvem um **plano
declarativo**; o núcleo executa a mecânica estável. Contrato em
[`docs/FOGO/contratos.md`](FOGO/contratos.md) §6.3. Cada driver implementa
`loader_versions(ctx)` e `loader_plan(ctx)`.

- **Fabric:** `loader_versions` lê `https://meta.fabricmc.net/v2/versions/loader`;
  `loader_plan` devolve o `version_json` de
  `/v2/versions/loader/{game}/{loader}/profile/json` (já herda de `{game}` via
  `inheritsFrom`).
- **Quilt:** análogo em `https://meta.quiltmc.org/v3/...`.
- **Forge:** descobre build via index/promotions; baixa o
  `install_profile.json`/`version.json` e devolve `libraries`, `processors` e
  `data` como plano. O host **executa** os `processors` com a JVM gerenciada.
- **NeoForge:** `https://maven.neoforged.net/releases/net/neoforged/neoforge/`
  (maven-metadata) + installer semelhante ao Forge.

Execução (núcleo estável): `loaders/plan.rs` baixa `files`/`libraries`, mescla o
version JSON (`inheritsFrom`), aplica `main_class`/`args`/classpath e roda
`processors`. Loaders exigem JVM mesmo antes da JVM do jogo — usar a JVM
gerenciada (bootstrap: baixar Java 17/21 primeiro).

### 5.5 Instâncias (FEITO modelo básico + escopo por usuário)

- `Instance { name, folder, game_version, loader, java_major_override, java_path, java_args, owner }` (`java_args` = argumentos da JVM editáveis por instância; nenhum outro arg Java mora na instância nem no Rust). **Sem campo id/UUID**: a pasta é a identidade — `folder` é o slug do nome fixado na primeira gravação (renomear o `instance.json` à mão não move a pasta); UUID é só da conta do jogador.
- Escopo por usuário lógico, pasta global: as instâncias vivem em
  `<raiz>/instances/<nome>/` (o próprio game dir, sem subpasta); a GUI
  lista as do usuário ativo (filtro pelo `owner` do `instance.json`) e
  cada instância guarda suas próprias configs (Java) em `instance.json`.
- Diretórios: `instances/<nome>/{mods,resourcepacks,shaderpacks,...}` (game dir direto).
- `Instance::new(name, game_version, owner)`, `load_dir(dir)`, `save`
  e helpers de diretório já existem. Layout antigo (`users/<owner>/instances/<uuid>/minecraft/`)
  e o `settings.json` legado da raiz (→ `users/<ativo>/settings.json`) são migrados no boot pela rotina `root/boot.f` (migração em `.f`, nunca no Rust).

### 5.6 Gerenciamento de conteúdo (requisitos centrais)

Aplica-se a **Mods**, **Resource Packs**, **Shaders** e **Modpacks**.
Cada arquivo instalado tem uma entrada no índice (proveniência):
`{ source, project_id, version_id, filename, sha1, enabled, kind, name }`.

Operações por item:

1. **Excluir** — remove o arquivo do diretório e do índice.
2. **Desativar** — "esconde o pacote para que na inicialização ele não seja
   visível ao jogo". Implementação: renomear/estender o arquivo para que o
   jogo o ignore:
   - Mods: `Foo.jar` → `Foo.jar.disabled`.
   - Resource packs / shaders (`.zip`/pasta): `<nome>.zip` → `<nome>.zip.disabled`.
   - Guardar `enabled=false` no índice para a UI indicar e permitir **reativar**
     (renomear de volta). A UI marca visualmente como desativado.
3. **Checar atualização** — consultar a fonte pela versão mais nova compatível
   (loader + versão do MC) e comparar; se houver, botão "Atualizar"
   (baixa nova, remove antiga, atualiza índice).
   A checagem roda em segundo plano ao montar/atualizar a lista de
   conteúdo; sem versão nova, nenhum botão aparece.

**Leitura de metadados (de dentro do jar/zip):**

- Fabric: `fabric.mod.json` → `id`, `version`, `depends.minecraft` (range),
  `depends.fabricloader`, `depends.<mod>`.
- Quilt: `quilt.mod.json`.
- Forge: `META-INF/mods.toml` → `[[mods]] modId`, `version`,
  `[[dependencies.<id>]] modId="minecraft" versionRange="[1.20,1.21)"`.
- NeoForge: `META-INF/neoforge.mods.toml`.
- Resource packs: `pack.mcmeta` (`pack_format`, ranges por versão).
- Shaders: geralmente Iris/OptiFine; sem metadado de versão padronizado →
  tratar como "desconhecido" (não desativar automaticamente).

`content/version_range.rs` implementa faixas estilo Maven
(`[1.20,1.21)`, `>=1.20 <1.21`, `1.20.x`, `*`).

Custo de leitura/escrita: `read_mod_metadata` abre o zip **uma vez** por jar
e sonda as 4 entradas (`fabric.mod.json`, `quilt.mod.json`,
`META-INF/mods.toml`, `META-INF/neoforge.mods.toml`); a instalação de
modpack grava o índice em lote (`record_install_many`: um load+save só —
numa falha no meio, o lote parcial já baixado é gravado antes do erro).

### 5.7 Drivers via **Fogo** (tudo que varia)

**Princípio:** o núcleo Rust gerencia o que **não muda** (estado, arquivos,
hashes, classpath, launch, UI); tudo que é **externo e mutável** vira um driver
`.f` que devolve **dados/planos declarativos**. O Rust não conhece endpoints nem
formatos específicos: carrega o driver, chama a função da capacidade e executa a
mecânica estável. Especificação/contratos em [`docs/FOGO/contratos.md`](FOGO/contratos.md) §6.

| Capacidade | Driver | O que o `.f` descreve | O Rust executa |
|------------|--------|-----------------------|----------------|
| `source`   | Modrinth (shipped `find/modrinth.f`) | busca/projeto/versões/arquivos | baixar/instalar conteúdo |
| `loader`   | vanilla (init, shipped `load/vanilla.f`), Fabric, Quilt, Forge, NeoForge (`load/`) | versões + plano (libs/files/processors/args) | merge de version JSON, download, processors, launch |
| `runtime`  | Temurin shipped (`find/temurin.f` download + `load/generic_runner.f` lado load); GraalVM/OpenJ9 só possíveis/propostos (não shipped) | versões de JVM + URLs + flags padrão (`runtime_flags`) | baixar/extrair/selecionar `java`, aplicar flags |
| `game`     | manifesto Mojang (shipped `find/mojang.f`) | lista/JSON de versões | instalar/lançar |
| `root`     | serviços shipped `root/boot.f`, `root/routine.f` | `start_on_boot`/`routine` + super API | chamar no boot/timer, com `fs`/`process`/`http.download` gated |

Capacidades ortogonais (sem driver de domínio próprio): `network` libera
`http`/`archive`; `register` libera o registro (`function_export`/`function_call`,
helpers como `utils.f`); `module` não libera namespace — marcador de lib fora
do domínio (`misc/` ganha no loader). Ver `docs/FOGO/contratos.md` §6.

Assim, mesmo um launcher antigo suporta fontes/instaladores novos só trocando o
`.f`, sem recompilar.

#### Onde ficam os drivers

- **Boot semeia (padrão):** o executável escreve os `.f` default daquela
  versão do build em `<raiz>/drivers/{find,load,root,misc}/*.f`
  (e os idiomas em `languages/`) só onde faltarem; o runtime só lê do
  disco. Regra única: padrão/embutido = semeado no boot (drivers e
  idiomas). Configurações **não** são semeadas: são por usuário
  (`users/<owner>/settings.json`), com padrões em memória até salvar.
  Configurações > "Forçar recriação dos drivers padrão" sobrescreve só os
  arquivos default shipped (extras do usuário ficam intactos). Idem para
  os idiomas: Configurações > "Forçar reescrita das linguagens padrão"
  reescreve os JSONs shipped em `languages/` (extras intactos) e recarrega
  o dicionário do idioma ativo na hora.
- **Do usuário (extras/overrides):** `<root>/drivers/find/*.f`, `load/*.f`
  e `root/*.f`. Um driver com o mesmo `id` na mesma pasta (`meta()`)
  sobrescreve o anterior — corrigir/adicionar sem recompilar.
  Pastas antigas no topo da raiz (`<raiz>/sources/` etc., pré-2026-12-10)
  e as categorias antigas sob `drivers/` não são mais lidas.
- **Segredos:** nunca no `.f`; usar `env.get("FOGUEIRA_...")` (só envs com esse
  prefixo são expostas).
- **Root (`root/`):** serviço de background **sempre chamado** —
  `boot.f` roda via `start_on_boot` em todo boot (depois da semeadura, antes da GUI carregar
  idioma/configurações); `routine.f` roda a cada `routine_sleep_time` do
  `meta()` no tick da GUI (padrão 5000ms). Só é aceito como root quem
  está em `root/` **e** declara `root` nas `capabilities` — só
  ele recebe a super API (`fs`, `process`, `http.download`). Usar o
  registro é a capacidade **`register`** (qualquer pasta, `misc/`
  inclusa): quem a declara usa `register.function_export([...])` no
  topo do `.f` e ganha `register.function_call(registro, função,
  args)` — com retorno, recebendo `call_filepath`/`call_fileregister`
  (caminho e `meta.id` do chamador) antes dos args, inclusive rotina
  chamando a si mesma. A capacidade **`module`** não libera
  namespace: é o marcador "lib fora do domínio" — tudo em `misc/`
  ganha `module` automaticamente no loader (única exceção por
  pasta) e a seleção de domínio filtra `c != "module"` via
  `iter_where` genérico, em qualquer pasta. **Toda migração de formato é rotina** (ex.: a
  `boot.f` shipped injeta o bloco `meta` em JSONs de idioma antigos
  preservando textos e migra instâncias/settings legados) — embutir
  migração no núcleo é proibido. Ver `docs/FOGO/contratos.md` §6.6–§6.7.

#### Contrato por capacidade (ver `docs/FOGO/contratos.md` §6)

```lua
-- meta() (obrigatória em todo driver)
function meta() -> { id, name, capabilities, kinds? } end

-- capacidade source (implementada)
function search(ctx) -> { total, items } end
function project(ctx) -> project end
function versions(ctx) -> [version] end
function hash_lookup(ctx) -> version | nil end   -- opcional
-- download(ctx): reservado, NÃO chamado pelo host na 0.1.0 (usa files[].url)

-- capacidade loader (implementada)
function loader_versions(ctx) -> [ { version_id, stable? } ] end
function loader_plan(ctx) -> plan end            -- libs/files/processors/args
function content_paths(ctx) -> pastas end        -- obrigatória no driver dono da instância (sem ela/sem os 4 campos, erro)

-- capacidade runtime (implementada)
function runtime_versions(ctx) -> [ { id, version, url, os, arch, ... } ] end
function runtime_flags(ctx) -> [string] end         -- opcional (política de flags da JVM)

-- capacidade game (implementada)
function game_versions(ctx) -> [ { id, type, url, sha1? } ] end
function game_plan(ctx) -> plan end              -- client/libraries/assets (args vazios no shipped mojang.f: vêm do plano do loader/manifesto)

-- capacidade root (implementada, serviço de background + super API)
function start_on_boot(ctx) -> nil end                  -- todo boot, meta start_on_boot=true (boot.f)
function routine(ctx) -> nil end       -- meta is_routine=true + routine_sleep_time (routine.f)

-- capacidades de stdlib (ortogonais às de domínio)
-- "network" libera http/archive; "register" libera o registro (function_export/function_call)
-- "module" libera nada: marcador fora do domínio (misc/ ganha no loader)
```

`ctx` carrega entradas normalizadas por capacidade (source: query, kind,
game_version, loader, sort, limit, offset, project_id, sha1; loader:
game_version, loader_version; runtime: os, arch, major; runtime_flags:
major). O driver pode fazer HTTP
(`http.request`), ler JSON (`json.parse`/`encode`), usar `str.*`, `push`, `len`.
Isso cobre uma fonte completa (busca com filtros/facets, projeto, versões
e arquivos) **sem nenhum código por fonte no Rust**; loaders/runtimes só
devolvem planos.

#### Costura em Rust

```rust
// capacidade source (implementada)
pub trait ModSource {
    fn meta(&self) -> &SourceMeta;
    fn search(&self, q: &SearchQuery) -> Result<SearchResults>;
    fn project(&self, id: &str) -> Result<Project>;
    fn versions(&self, id: &str, game_version: Option<&str>, loader: Option<&str>) -> Result<Vec<ProjectVersion>>;
    fn hash_lookup(&self, sha1: &str) -> Result<Option<ProjectVersion>>;
    fn download(&self, version: &ProjectVersion) -> Result<Vec<u8>>; // opcional
}

// capacidades loader/runtime/game (implementadas)
pub struct LoaderPlan { inherits_from, main_class?, version_json?, libraries, files, processors, jvm_args, game_args, data }
pub struct RuntimeCandidate { id, version, os, arch, url, sha256?, size?, archive }
pub struct GamePlan { version_id, main_class?, java_major?, jvm_args, game_args, client, libraries, asset_index }
```

- Cada capacidade tem um adaptador fino sobre `&Driver` (`FogoSource`,
  `FogoLoader`, `FogoRuntime`, `FogoGame`) que chama a função do contrato e
  converte `Value` ↔ tipos normalizados/planos.
- O `DriverRegistry` (`drivers.rs`) carrega os `.f` **do disco**
  (`<raiz>/drivers/{find,load,root,misc}/*.f`), remove duplicados por
  `(pasta, id)` (o posterior sobrescreve; pares find/load com o mesmo
  id coexistem) e indexa por **capacidade**. No loader, drivers
  de `misc/` ganham a capacidade `module` automaticamente (única
  exceção por pasta); a seleção de domínio usa o callback
  genérico `iter_where(|d| !d.has_capability("module"))`
  (`is_domain_driver()`), sem checar pasta de novo. O boot semeia
  os defaults antes; o registro nunca lê embutidos.
- **Custo de carga (2026-12-11):** cada carga de driver faz **um parse só**
  — sonda do `meta()` e carga gated compartilham a mesma AST
  (`parse_source`/`probe_meta_from_program`/`from_program_gated`, sonda
  ainda antes dos namespaces); os rótulos de erro do parser são closures
  lazy (zero resolução de dicionário no caminho de sucesso); o dicionário
  de idiomas é cacheado com chave `(raiz, idioma)` validada por
  fingerprint de metadados (nome+tamanho+mtime — edição e reescrita
  forçada invalidam; o embutido virou `OnceLock`); e `archive.json_at`
  memoiza a última URL por carga do módulo. Na GUI, `refresh_driver_infos`
  reusa o snapshot `App.drivers` (só lê do disco se `None`; a recriação
  forçada dos drivers padrão invalida antes) — `.f` editado à mão com o
  app rodando só entra após recriação forçada ou reinício. O registro
  segue reconstruído por job em background (3–5 cargas por Jogar), agora
  barato.

#### Tipos normalizados (independentes de fonte)

```rust
enum ContentKind { Mod, ResourcePack, Shader, ModPack, Datapack }

struct SearchQuery { text, kind, game_version, loader, sort, limit, offset }
struct SearchHit   { id, name, description, author, icon, downloads, kind }
struct ProjectVersion { id, name, version_number?, date_published?, game_versions, loaders, release_type, dependencies, files }
struct VersionFile { url, filename, sha1, sha512, size, primary }
```

A UI só conhece esses tipos. Instalar = pegar `VersionFile.url` e salvar em
`mods/`, `resourcepacks/`, etc.

#### Linguagem Fogo (resumo; detalhes em `docs/FOGO.md`)

- Lua-like: blocos `... end`, `nil`, `..`, `function`; Python-like:
  listas/mapas, índices base 0, `and/or/not`. (Sem `local`: atribuir declara.)
- Valores: nil, bool, number(f64), string, list, map, function (closures).
- Biblioteca: `http`, `json`, `env`, `url`, `str`, `len`, `type`, `push`,
  `keys`, `range`, `log`, `error`, `assert`.
- Interpretação **tree-walking** (sem bytecode) com limites de passos/recursão
  e sandbox por capacidade (presence-gated): builtins puros são de todos;
  `http`/`archive` exigem `network`; `fs` gravável/`process`/`path`/
  `http.download` só de root aceito (em `root/`); `fs` somente-leitura de
  `java/` + `path` exigem `runtime`.

As capacidades (`ModSource`, `FogoLoader`, `FogoRuntime`, `FogoGame`) são a
única costura que o resto do código conhece. **Proibido** ramificar no núcleo
por nome de driver/fonte/loader: ids vêm dos dados (`meta()`/registro).
Exceção consciente: nomes de *formatos públicos* em disco
(`fabric.mod.json`, `mods.toml`, `pack.mcmeta`, `modrinth.index.json`,
coordenadas Maven) — são specs de arquivo, não lógica de driver.

### 5.8 Modpacks

- Formato **`.mrpack`**: zip com `modrinth.index.json`
  (`files[]` com `path`, `downloads[]`, `hashes`, `env`) + `overrides/`.
- **Implementado** (`content/mod.rs::install_modpack` + página Explorar):
  cria instância, deriva MC/loader das `dependencies` (genérico: tira o
  sufixo `-loader` e confirma o driver `loader` no registro), baixa `files`
  com SHA-1 e extrai `overrides`/`client-overrides`.
- Futuro: manter link para atualizar a instância importada quando o pack
  ganhar versão nova.

## 6. GUI / UX (inspirada no SKLauncher) — estado atual

- **Barra lateral:** Início, Instâncias, Conta, Configurações, Explorar,
  Conteúdo, Console, Sobre.
- **Início:** conta ativa (sem UUID), instância selecionada
  (Java efetivo), botões **Jogar** e **Parar**. Rodapé fixo de 1 linha
  (mensagens longas truncam).
- **Instâncias:** criar (nome, versão via seletor com busca, loader via
  seletor de drivers), selecionar, editar
  (nome/versão/loader/Java/argumentos Java) e excluir — exclusão
  sempre com confirmação (conta, instância e conteúdo idem).
- **Conta:** lista mínima (**Editar**/**Excluir** por usuário — ativar fica
  dentro do Editar). A subpágina Editar mostra o nome, o tipo de geração do
  UUID ("gerado pelo padrão v4/v3" ou personalizado) e o UUID **censurado**
  (`••••…`) atrás do toggle Mostrar/Ocultar (censura de novo ao sair da
  subpágina ou da página); botões **Regenerar v3**/**Regenerar v4** e campo
  de UUID personalizado.
- **Explorar:** fonte e tipos vindos do registro (`meta()`), busca filtrada
  por MC+loader da instância **paginada** (`1/5`, anterior/próxima; zera em
  nova busca, ao sair da página ou ao trocar fonte/categoria); versões do
  projeto → instalar em background (modpack cria instância nova).
- **Conteúdo instalado:** escanear → checagem automática de atualizações
  (botão **Atualizar só aparece se houver versão nova** mais nova que a
  instalada, pela declaração da fonte), ativar/desativar, excluir com
  confirmação.
- **Configurações (do usuário ativo):** idioma (seletor — aplica e persiste
  na hora, no arquivo do usuário), provedor de Java, **Forçar
  recriação dos drivers padrão** (sobrescreve os `.f` shipped em
  `drivers/`; extras do usuário intactos) e **Forçar reescrita das
  linguagens padrão** (reescreve os JSONs shipped em `languages/`; extras
  intactos, dicionário recarregado na hora). Sem campo de memória: heap/flags
  são literais do driver de runtime, ajustáveis por instância em
  `java_args`.
- **Console:** saída do jogo + ações, caminho do log, limpar/abrir pasta.
- **Sobre:** versão do app e licenças de terceiros (dependências com
  notice obrigatório do `cargo metadata`, em `LICENSES.md`).
- **i18n:** a base são os `languages/*.json` semeados no boot (9 idiomas:
  inglês — base de fallback —, pt-BR, espanhol, alemão, francês, russo,
  japonês, chinês simplificado e árabe; todos com as mesmas chaves e
  placeholders, cobertos por teste de paridade). **Nenhum idioma é
  conhecido pelo núcleo**: cada JSON declara seu `meta` (`id`, `name`,
  `default`, `aliases`) e a lista vem da varredura de `languages/` —
  soltar um JSON novo basta, sem recompilar; o padrão é o de
  `meta.default` (arquivos antigos sem `meta` são migrados pela rotina
  `boot.f`). Exceção consciente: o idioma padrão embutido (selecionado pelo
  `meta.default` embutido, nunca por nome) só é fallback quando a resolução
  em disco via `tr_default` falha por caminhos irresolvíveis; o caminho
  normal é o JSON semeado em `languages/`. O núcleo lê
  os arquivos e os converte para `HashMap<languages::Text, String>` (enum
  tipado por local de uso). UI e progresso usam esse mapa; o idioma ativo
  é um id no `settings.json` **do usuário** e o seletor (busca + lista,
  estilo Minecraft) aplica na hora.

Estado de UI: struct raiz `App` (`crates/gui/src/app/mod.rs`) guarda `Paths`,
`Settings`, contas/instâncias carregadas, seleções, canais dos jobs em
andamento e as traduções do idioma ativo.

## 7. Dependências atuais

Workspace: `serde`, `serde_json`, `uuid`, `md-5`, `sha1`,
`sha2`, `directories`, `zip`, `flate2`, `tar`, `iced` (GUI). O transporte
HTTP padrão é o `curl` do sistema (`http::CurlClient`, sem build scripts);
`reqwest` bloqueante fica atrás da feature `reqwest` do core. Faixas de
versão são próprias (`content/version_range.rs`, estilo Maven + `~`/`^`).
Dependências comentadas no `Cargo.toml` da raiz (`tracing`, `tokio`,
`anyhow`, `semver`) seguem **não ativadas** — só entram quando um uso real
pedir.

## 8. Estado atual e próximos passos

> Princípio: tudo que **varia** (fontes, loaders, runtimes, jogo) é driver
> `.f`; o núcleo Rust executa o que **não muda**. A stdlib do Fogo cresce
> **sob demanda** (funções novas quando um driver precisar).

**Release 0.1.0** (2026-12-09): auditoria completa (núcleo, GUI,
segurança/HTTP endurecido, integridade por hash, portabilidade 100% na
pasta `fogueira/`) + correção pós-release do `--proto` do curl
(`=http,https`) e do legado pré-1.13 (`minecraftArguments`) no `mojang.f`.
Validado ao vivo pelo usuário: mundo em instância vanilla offline e JVM
gerenciada sem Java instalado.

**O que já funciona (tudo via drivers `.f`, núcleo genérico):** vanilla
offline completo (manifesto→plano→install idempotente→launch com
streaming); JVM gerenciada pelo `majorVersion` do manifesto (download
SHA-256; heap/flags literais do driver via `runtime_flags` + `java_args`
editáveis por instância — nenhum arg Java, nem de memória, mora no Rust);
loaders Fabric/Quilt/Forge/NeoForge como planos (merge de
version JSON, libraries/files/processors executados pelo núcleo);
Explora Modrinth com paginação e instala mod/textura/shader/modpack
(`.mrpack` com files+overrides); gestão de conteúdo com proveniência
(ativar/desativar/excluir/atualizar — botão só quando há versão nova,
checada ao montar a lista); contas offline com UUID de jogador aleatório
por conta (regenerar/personalizar na página Conta); i18n tipado
por usuário em 9 idiomas; exe único portátil. **Fase pré-lançamento
(0.1.1, em curso):** fontes Noto embutidas (subset OFL, ver
`crates/gui/assets/fonts/OFL.txt`) — abrir o seletor de idioma paniquava
a cache de glifos do cosmic-text no fallback de sistema p/ árabe/CJK;
Fogo ganhou `try ... except ... end`; auditoria dos drivers shipped
(3 subagentes) corrigiu `mojang` (`${user_properties}`), `temurin`
(macOS `mac`+fallback x64), versões Fabric por jogo, `stable` do Quilt,
URLs Maven vazias e `data`/tokens de processors no Forge/NeoForge e no
`boot.f` (isolamento por arquivo, escrita atômica). **iced 0.14**
(cosmic-text novo: a 0.13 paniquava com overflow da glyph cache na
página Configurações em árabe) e **`RULES.md`** fixando a fronteira:
Rust = UI + gerenciamento básico + linguagem Fogo; drivers `.f`
sabem de linguagem/JVM/instalação (ex.: o `vanilla.f` legado declara
o `-Djava.library.path` no plano; cache de plano invalidado por
hash do fonte do driver). Registro entre módulos renomeado:
`register.function_call` (só com a capacidade `register`) +
`register.function_export`; o namespace `core` não existe, e a
capacidade `module` restou como marcador fora do domínio (`misc/`
ganha automaticamente no loader; seleção filtra `c != "module"`).

**Preparação da v2 (2026-12-10, `2.0.0`):** versionamento em marco
único (`v1`, `v2`, `v3`…; tag `v1` retroativa sobre a release 0.1.0,
mantida também como `v0.1.0`). Os 28 commits após a preparação da
0.1.1 (`963c7af`) foram colapsados em 8 commits temáticos por
âncoras (i18n/rotinas/eras mojang → fontes v2 + `try/except` +
auditoria → iced 0.14 + legado mojang → taxonomia find/load/root →
splits de auditoria → runtime unificado → fix Fabric → instâncias
por nome), preservando as árvores-âncora; o WIP de namespaces por
presença (`register`/`network`, `misc/` + filtro `module`, hardening
de `fs`, textos i18n de contrato) entrou fatiado em 6 commits. Fora
  do escopo: campo de versão no `meta()` de driver/idioma e
  shim de compatibilidade para `core.*` — a regra “sem versão na v1” de
  `FOGO/evolucao.md` segue valendo, e drivers antigos sem
  `network`/`register` quebram em runtime após o upgrade (o seed nunca
  sobrescreve: force a recriação em Configurações).
  **Polimento pré-push (2026-12-10):** diagnósticos todos via
  `Text` (405 chaves em paridade; `err_default` do disco), `register`
  com gating estrito (sonda do `meta()` antes do topo), trio
  `-cp`/`${classpath}`/main declarado pelos drivers `load`,
  `java_major` no `generic_runner.f`, `content_paths` obrigatório e
  sem heurística `ERRO` no log — ver
  `docs/SESSIONS/2026-12-10-v2-polish-details.md`.

### Próximos passos

- [ ] Atualizar instância importada de modpack quando o pack ganhar versão
  nova (link de proveniência do `.mrpack`).
- [ ] Validar Forge/NeoForge ao vivo contra installers reais (processors).
- [ ] Temas/ícones, atalhos, empacotamento (instalador).
- [ ] Testes de integração headless (CLI interna só para testes).
- [ ] Telemetria local de logs (básico feito: arquivo por sessão em
  `logs/`, espelho do console) e tratamento de erro amigável.

**Limitações conhecidas** (documentadas, não bloqueantes):

- Forge/NeoForge: executor de `processors` pronto, **sem validação ao
  vivo** contra installers reais — experimental. Tokens `{INSTALLER}`/
  `{ROOT}` e entradas `data` internas do installer (`/data/...`) ainda
  não resolvem (coordenadas `[g:a:v@ext]` já viram arquivo Maven).
- Hash fail-open residual onde o driver omite checksum: libraries/
  processors de loader e objetos de asset já presentes (mitigado em JVM
  nova, asset index, natives/client com hash). Sandbox Fogo sem
  allowlist de host/IP: driver `.f` é código do usuário (o curl já é
  restrito a http/https). Parser do Fogo sem limite de profundidade de
  aninhamento (driver local malicioso pode travar o processo).
- Atualizar instância importada de modpack quando o pack mudar (acima).
- Seed nunca sobrescreve arquivo existente (exceto as recriações forçadas
  de drivers e de idiomas em Configurações): drivers editados à mão ficam;
  para pegar driver default
  novo nesta versão, apague o arquivo ou force a recriação. O mesmo vale
  para os JSONs de idioma em `languages/`. Raízes antigas
  com drivers no topo (`sources/` etc.) são ignoradas — os defaults são
  semeados em `drivers/`.
- Lançamento pré-1.6 (`rd`/alpha/beta/1.2–1.5): o `mojang.f` monta o
  plano (args normalizados, Java 8), mas o cliente antigo espera os
  assets em layout de recursos (`--assetsDir`), não na loja hasheada —
  falta ao host instalar a cópia virtual/de recursos dessas eras.
- Portabilidade pressupõe: escrita na pasta do exe, `curl` no PATH,
  internet nos primeiros downloads. Caches de driver de GPU/SO e
  preferências do processo do jogo (JVM) ficam fora do controle do app.

**Correção pós-release (2026-12-09, já na 0.1.0):** o `--proto` do curl
estava `=http:https` (quebrava toda a rede; sintoma no driver `mojang`) →
`=http,https` em `http/curl.rs` (`proto_flags()` + teste de regressão);
o `mojang.f` passou a ler o legado `minecraftArguments` (pré-1.13).
Detalhe nas sessões de 2026-12-09.

## 9. Convenções de código

- Núcleo **sem** dependência de GUI.
- Nomes de código em **inglês**; comentários/docs em **português**; strings de
  UI/progresso **sempre** via chaves dos `languages/*.json` (nada hardcoded
  em pt-BR na GUI nem nas mensagens de progresso do núcleo).
- **O núcleo nunca conhece drivers pelo nome**: nenhuma ramificação por
  id de fonte/loader/runtime/jogo fora dos `.f`/testes. Dados de formato
  público (nomes de arquivo de metadados, coordenadas Maven) são specs,
  não drivers — ver §5.7.
- Erros tipados no core via `Display`/`Error` manuais, localizados por
  `languages::Text` (sem dependência `thiserror`).
- Nunca `panic!`/`unwrap()` em caminho de dados do usuário no core; propagar
  `Result`. `expect` apenas para invariantes realmente impossíveis.
- Serde: `#[serde(default)]` e `rename_all` para evoluir formatos.
- Funções pequenas, módulos coesos, sem "god file".
- Downloads sempre verificados por hash e idempotentes.
- Async apenas na borda de I/O; lógica pura em funções síncronas testáveis.
- Git: commits em **inglês** no padrão Conventional Commits
  (`feat:`/`fix:`/`docs:`/`refactor:`/`test:`/`chore:`), uma mudança por commit.

## 10. Comandos

```powershell
cargo check --workspace
cargo test --workspace
cargo run -p fogueira
cargo clippy --workspace --all-targets
cargo fmt --all
.\build.ps1                 # ícone (fire_icon) + builds release x86_64 -> dist/
.\build.ps1 -Target linux   # só Linux (via zigbuild; baixa zig se faltar)
```

Build multiplataforma: `./build.ps1` na raiz gera `crates/gui/icon.ico`
(port PowerShell de `fire_icon` em `main.rs`, PNG 256 em container ICO),
embute no `.exe` Windows (`build.rs` + `winresource`) e produz
`dist/fogueira-windows-x86_64.exe` + `dist/fogueira-linux-x86_64` (Linux
via `cargo-zigbuild` + zig, baixados para `.tools/` na primeira vez)
com `dist/SHA256SUMS.txt`.

## 11. Riscos e questões abertas

1. **"Forge" como fonte:** Forge não é repositório de mods; a fonte
   embarcada é o `modrinth.f`. Adicionar outra fonte = escrever um novo
   `.f` de capacidade `source`. Loaders (Fabric/Quilt/Forge/NeoForge)
   são drivers de capacidade `loader` que devolvem planos; o núcleo
   executa a mecânica estável (merge, classpath, processors).
2. **JVM:** meta é **desempenho máximo** (resolvido). Padrão Temurin/HotSpot +
   flags de GC estilo Aikar's **declaradas pelo driver** (`runtime_flags` —
   o núcleo não fixa nenhuma flag); argumentos por instância editáveis na
   edição da instância. Validar flags por versão de Java.
3. **Forge/NeoForge:** os `processors` exigem execução com a JVM gerenciada.
   O driver devolve o plano; o núcleo roda os processors (mecânica estável).
   Testar em várias versões.
4. **Legal/EULA:** baixar apenas arquivos oficiais; não redistribuir.
5. **Assets:** grande volume; prever retomada, cache e paralelismo moderado.

## 12. Como retomar (próxima sessão)

1. Leia `AGENTS.md` e este `PLAN.md`. Para drivers/capacidades, leia
   [`docs/FOGO.md`](FOGO.md).
2. Rode `cargo check --workspace` e `cargo test --workspace`.
3. Escolha o próximo passo em aberto (seção 8) e atualize esta seção.
4. Siga o layout de módulos da seção 3.2/3.3 ao criar arquivos.
5. Ao introduzir dependências, descomente-as no `Cargo.toml` do workspace e
   adicione via `workspace = true` no crate correspondente.
6. Ao alterar contratos/dependências de drivers, atualize `docs/FOGO/contratos.md`
   (contratos por capacidade) e este roadmap.
