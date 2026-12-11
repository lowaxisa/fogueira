# Fogueira — Arquitetura

> **Dono único da arquitetura**: visão/objetivos, decisões técnicas, JVM,
> árvore de módulos, layout em disco, subsistemas (mecânica estável),
> GUI/UX e dependências. Sem status nem histórico — estado atual,
> próximos passos, limitações conhecidas e marcos de release vivem em
> [`docs/STATUS.md`](STATUS.md).
>
> Regras de estado (quem pode saber o quê): [`RULES.md`](../RULES.md).
> Convenções, comandos e como retomar: [`AGENTS.md`](../AGENTS.md).
> Contratos/capacidades/linguagem Fogo (dono único):
> [`docs/FOGO/contratos.md`](FOGO/contratos.md) e o índice
> [`docs/FOGO.md`](FOGO.md).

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
2. Tudo em Rust; um único binário portátil (GUI iced).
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
| Logs        | log próprio (`logging.rs`)       | Sessão + espelho contínuo, com flush explícito. |
| Datas dirs  | `directories`                    | `ProjectDirs` por SO + `FOGUEIRA_HOME`. |

Decisões resolvidas (antigas questões abertas): a fonte embarcada de
conteúdo é o driver `source` (`modrinth.f` — Forge não é repositório de
mods); loaders são drivers de capacidade `loader` que devolvem planos e o
núcleo executa a mecânica estável (§5.4); legal/EULA = baixar apenas
arquivos oficiais, nunca redistribuir (§1, objetivo 4); assets têm volume
grande — cache e paralelismo moderado no executor (§5.2).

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
├── docs/PLAN.md              índice de documentos (este conjunto)
├── crates/
│   ├── base/                 fogueira-base (lib: paths, erros, i18n, HTTP, logging)
│   ├── fogo/                 fogueira-fogo (lib: linguagem dos drivers)
│   ├── core/                 fogueira-core (lib de domínio, sem GUI)
│   └── gui/                  fogueira (bin, iced)
└── target/
```

O core é uma biblioteca pura. A GUI é uma casca fina que envia comandos e
recebe eventos do core. Uma futura CLI poderá reutilizar o core.

### 3.2 Árvore de módulos

Quatro crates: `base` (fundação compartilhada), `fogo` (linguagem), `core`
(domínio, reexporta `base` e `fogo`) e `gui` (casca iced).

`crates/base/src` (pacote `fogueira-base`):

```
lib.rs
error.rs                 # FogueiraError + Result
paths.rs                 # layout de diretórios (raiz portátil/ProjectDirs/FOGUEIRA_HOME)
logging.rs               # logs/fogueira-<sessão>.log + espelho fogueira.log (32 arqs/10 MB; BufWriter 64 KiB, flush no tick/saída ou em ERROR)
util.rs                  # utilitários pequenos
languages.rs             # Language (meta dos JSONs em disco, sem idioma conhecido)/Text -> mapa
  seed.rs                # tabela de seed dos JSONs default
  tests.rs               # descoberta/paridade
  text.rs                # enum Text (variantes por local de uso)
  text_key.rs            # key(): chave do JSON de cada variante Text
  text_from.rs           # from_key(): chave do JSON -> variante
http/
  mod.rs                 # trait HttpClient + helpers (get_text, sha1/sha256, download_file)
  curl.rs                # CurlClient (padrão; curl do sistema via arquivos temp)
  reqwest.rs             # ReqwestClient (feature `reqwest`)
../assets/languages/     # 9 JSONs shipped (english é o meta.default)
```

`crates/fogo/src` (pacote `fogueira-fogo`, ver `docs/FOGO.md`):

```
lib.rs                   # FogoModule: carregar .f e chamar funções do contrato
lexer.rs                 # tokens + linha/coluna (tolera BOM)
ast.rs                   # nós de expressão/statement
parser/                  # recursive descent por precedência (mod: cursor/parse; guards: tetos anti-aninhamento; stmt; expr)
value.rs                 # Value, truthiness, igualdade, conversões
interp/                  # avaliador tree-walking + escopos + limites (mod: exec/eval; call; index)
stdlib/                  # builtins puros + registro (builtins diretos) + namespaces por capacidade (mod: helpers/path; pure; register; network; json)
fs_api.rs                # namespace fs escopado (root gravável / runtime read-only)
super_api.rs             # process.spawn/kill/wait + http.download (só root aceito)
error.rs                 # FogoError com posição
```

`crates/core/src` (pacote `fogueira-core`):

```
lib.rs                   # reexporta fogueira_base::{error,http,logging,paths,util} e fogueira_fogo como fogo
boot.rs                  # ensure_defaults: semeia drivers+idiomas (só onde faltam) e roda as rotinas de boot
settings.rs              # preferências por usuário (users/<username>/settings.json)
accounts.rs              # contas offline; pasta pelo nome literal, player_uuid v4 padrão (v3/v4/custom na edição)
instance.rs              # Instance (folder é a identidade; sem id/UUID) + LoaderRef opaca (kind:version)
languages.rs             # extensão de domínio: current_language/err (conta ativa + settings)
drivers.rs               # DriverRegistry genérico (só lê do disco)
  seed.rs                  # tabela de seed/recriação do boot
  routines.rs              # rotinas root de boot/periódicas
  tests.rs                 # testes de gating de capacidades e registro
sources/
  mod.rs                 # tipos normalizados + trait ModSource + ContentKind
  runtime.rs             # FogoSource: adapta driver `source` ao trait
minecraft/
  mod.rs                 # declarações do módulo minecraft
  game.rs                # FogoGame (capacidade `game`) -> GamePlan
  version_args.rs        # merge dos args do JSON de versão herdado por loader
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
../assets/drivers/       # defaults SOMENTE p/ o boot semear em disco
  find/                  # mojang.f, temurin.f, modrinth.f
  load/                  # vanilla.f, fabric.f, quilt.f, forge.f, neoforge.f, generic_runner.f
  root/                  # boot.f, routine.f, utils.f
# runtime (não shipped): <raiz>/drivers/misc/ criada vazia no boot — libs do usuário, ganham `module` no loader
```

### 3.3 Árvore da GUI (`crates/gui/src`)

```
main.rs                  # bootstrap iced, ícone procedural, exe único/portátil
app/
  mod.rs                 # App, Page, Default, estado (helpers de domínio)
  message.rs             # Message, eventos de job (Install/Content/Poll)
  text.rs                # tr/say/log traduzidos da casca
  subscription.rs        # relógio da GUI (tick 250/1000 ms + F11)
  manage.rs              # contas (criar/ativar/excluir) + instância (salvar/excluir)
  play.rs                # pipeline Jogar em thread + dreno do console
  fetch.rs               # jobs de listas/busca (versões do jogo/loader, search c/ paginação, versões do projeto)
  content_jobs.rs        # jobs de conteúdo (instalar .mrpack/arquivo, atualizar)
  content_scan.rs        # scan do conteúdo instalado (job em thread)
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
canais no `Tick` (250 ms) da subscription. A GUI não usa runtime async próprio;
a feature `tokio` do iced existe só para o relógio (`iced::time::every`) —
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

Downloads são sempre verificados por hash e idempotentes; async só na
borda de I/O, lógica pura em funções síncronas testáveis (mecanismo em
§3.4; convenções de código vivem no [`AGENTS.md`](../AGENTS.md), que é o
dono único delas — aqui só o ponteiro).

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

### 5.1 Contas offline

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
   lista de versões + URL do JSON de cada uma.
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

Observação: downloads idempotentes (pula o que já existe e está
válido). Retomada parcial (`.part`/Range) **não implementada** —
hoje o host baixa o corpo inteiro e escreve o destino.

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
   `${clientid}`, `${auth_xuid}`. Resolução customizada fica desligada:
   as rules que pedem `--width`/`--height` não casam (sem feature).
6. **Spawn:** `std::process::Command` (+ threads para stdio), capturar
   stdout/stderr e emendar no console da UI (streaming). Registrar código
   de saída.
7. Suportar `--versionType` e conta offline corretamente (legacy).

### 5.4 Loaders (drivers `loader` via Fogo)

Loaders são **drivers Fogo** (capacidade `loader`) que devolvem um **plano
declarativo**; o núcleo executa a mecânica estável. Contrato em
[`docs/FOGO/contratos.md`](FOGO/contratos.md) §6.3 (dono único). Cada driver implementa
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

### 5.5 Instâncias

- `Instance { name, folder, game_version, loader, java_major_override, java_path, java_args, owner }` (`java_args` = argumentos da JVM editáveis por instância; nenhum outro arg Java mora na instância nem no Rust). **Sem campo id/UUID**: a pasta é a identidade — `folder` é o slug do nome fixado na primeira gravação (renomear o `instance.json` à mão não move a pasta); UUID é só da conta do jogador.
- Escopo por usuário lógico, pasta global: as instâncias vivem em
  `<raiz>/instances/<nome>/` (o próprio game dir, sem subpasta); a GUI
  lista as do usuário ativo (filtro pelo `owner` do `instance.json`) e
  cada instância guarda suas próprias configs (Java) em `instance.json`.
- Diretórios: `instances/<nome>/{mods,resourcepacks,shaderpacks,...}` (game dir direto).
- `Instance::new(name, game_version, owner)`, `load_dir(dir)`, `save`
  e helpers de diretório já existem. Layout antigo (`users/<owner>/instances/<uuid>/minecraft/`)
  e o `settings.json` legado da raiz (→ `users/<ativo>/settings.json`) são migrados no boot pela rotina `root/boot.f` (migração em `.f`, nunca no Rust).

### 5.6 Gerenciamento de conteúdo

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

### 5.7 Drivers via **Fogo** (resumo — contrato mora em `docs/FOGO/`)

**Princípio:** o núcleo Rust gerencia o que **não muda** (estado, arquivos,
hashes, classpath, launch, UI); tudo que é **externo e mutável** vira um driver
`.f` que devolve **dados/planos declarativos**. O Rust não conhece endpoints nem
formatos específicos: carrega o driver, chama a função da capacidade e executa a
mecânica estável. **Contrato completo (assinaturas, `ctx`, tipos por
capacidade): [`docs/FOGO/contratos.md`](FOGO/contratos.md) §6 — dono
único; nada de contrato duplicado aqui.** Linguagem, stdlib e
implementação: [`docs/FOGO.md`](FOGO.md).

| Capacidade | Driver | O que o `.f` descreve | O Rust executa |
|------------|--------|-----------------------|----------------|
| `source`   | Modrinth (shipped `find/modrinth.f`) | busca/projeto/versões/arquivos | baixar/instalar conteúdo |
| `loader`   | vanilla (init, shipped `load/vanilla.f`), Fabric, Quilt, Forge, NeoForge (`load/`) | versões + plano (libs/files/processors/args) | merge de version JSON, download, processors, launch |
| `runtime`  | Temurin shipped (`find/temurin.f` download + `load/generic_runner.f` lado load); GraalVM/OpenJ9 só possíveis/propostos (não shipped) | versões de JVM + URLs + flags padrão (`runtime_flags`) | baixar/extrair/selecionar `java`, aplicar flags |
| `game`     | manifesto Mojang (shipped `find/mojang.f`) | lista/JSON de versões | instalar/lançar |
| `root`     | serviços shipped `root/boot.f`, `root/routine.f` | `start_on_boot`/`routine` + super API | chamar no boot/timer, com `fs`/`process`/`http.download` gated |

Capacidades ortogonais (`network`, `module`), namespaces
resolvidos do `meta()` por união de capacidades e registro entre
módulos como builtins diretos sem capacidade: o contrato mora em
[`docs/FOGO/contratos.md`](FOGO/contratos.md) §6 e a regra de
estado no [`RULES.md`](../RULES.md) — aqui só o ponteiro.

Assim, mesmo um launcher antigo suporta fontes/instaladores novos só trocando o
`.f`, sem recompilar. Cada capacidade tem um adaptador fino sobre o
`Driver` (`FogoSource`, `FogoLoader`, `FogoRuntime`, `FogoGame`) que chama
a função do contrato e converte `Value` ↔ tipos normalizados/planos; a UI
só conhece os tipos normalizados
(`sources/mod.rs`: `ContentKind`, `SearchQuery`, `SearchHit`,
`ProjectVersion`, `VersionFile` — forma exata no código/`docs/FOGO/`).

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
  `meta()` no tick da GUI — o shipped declara **30000 ms**; **5000 ms**
  é só o fallback do host (`DEFAULT_ROUTINE_INTERVAL_MS`) quando o
  `meta()` não declara `routine_sleep_time`. Só é aceito como root quem
  está em `root/` **e** declara `root` nas `capabilities` — só
  ele recebe a super API (`fs`, `process`, `http.download`). Regras do
  registro (builtins)/`module` e da migração em `.f`:
  [`RULES.md`](../RULES.md) e
  [`docs/FOGO/contratos.md`](FOGO/contratos.md) §6.6–§6.7.

#### Costura e linguagem (ponteiros — sem duplicar contrato)

- O `DriverRegistry` (`drivers.rs`) carrega os `.f` **do disco**
  (`<raiz>/drivers/{find,load,root,misc}/*.f`), remove duplicados por
  `(pasta, id)` (o posterior sobrescreve; pares find/load com o mesmo
  id coexistem) e indexa por **capacidade**; a seleção de domínio usa
  `iter_where(|d| !d.has_capability("module"))` (`is_domain_driver()`),
  sem checar pasta de novo. O boot semeia os defaults antes; o registro
  nunca lê embutidos.
- **Custo de carga:** cada carga de driver faz **um parse só** — sonda do
  `meta()` e carga gated compartilham a mesma AST; os rótulos de erro do
  parser são closures lazy; o dicionário de idiomas é cacheado com chave
  `(raiz, idioma)` validada por fingerprint de metadados (o embutido é
  `OnceLock`); `archive.json_at` memoiza a última URL por carga do
  módulo. Na GUI, `refresh_driver_infos` reusa o snapshot `App.drivers`
  (só lê do disco se `None`; a recriação forçada invalida antes).
- **Limites do Fogo** (guarda de profundidade/altura/JSON, erro tipado
  localizado): tetos e mecânica em
  [`docs/FOGO/implementacao.md`](FOGO/implementacao.md) §8 — dono único;
  aqui só o ponteiro.
- **Proibido** ramificar no núcleo por nome de driver/fonte/loader: ids
  vêm dos dados (`meta()`/registro). Exceção consciente: nomes de
  *formatos públicos* em disco (`fabric.mod.json`, `mods.toml`,
  `pack.mcmeta`, `modrinth.index.json`, coordenadas Maven) — specs de
  arquivo, não lógica de driver.

### 5.8 Modpacks

- Formato **`.mrpack`**: zip com `modrinth.index.json`
  (`files[]` com `path`, `downloads[]`, `hashes`, `env`) + `overrides/`.
- **Implementado** (`content/mod.rs::install_modpack` + página Explorar):
  cria instância, deriva MC/loader das `dependencies` (genérico: tira o
  sufixo `-loader` e confirma o driver `loader` no registro), baixa `files`
  com SHA-1 e extrai `overrides`/`client-overrides`.

## 6. GUI / UX (inspirada no SKLauncher)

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
  projeto → instalar em background (modpack cria instância nova). Com loader
  sem mods (meta `mods = false`, ex.: vanilla) fica sob o mesmo overlay
  escuro do Conteúdo.
- **Conteúdo instalado:** escanear → checagem automática de atualizações
  (botão **Atualizar só aparece se houver versão nova** mais nova que a
  instalada, pela declaração da fonte), ativar/desativar, excluir com
  confirmação. Com loader sem mods, overlay escuro no lugar da página.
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
- **i18n:** textos via variantes de `languages::Text` convertidas dos
  `languages/*.json` em disco (idiomas shipped em paridade de chaves,
  cobertos por teste — contagem atual no
  [`STATUS.md`](STATUS.md); descoberta pelo `meta` de
  cada JSON — soltar um JSON novo basta, sem recompilar). A regra
  (núcleo não conhece idioma pelo nome; exceção do embutido) mora em
  [`RULES.md`](../RULES.md) §"Idiomas humanos são dados" e no
  [`AGENTS.md`](../AGENTS.md) §i18n — aqui só o ponteiro, sem repetir a
  exceção. O idioma ativo é um id no `settings.json` **do usuário** e o
  seletor (busca + lista, estilo Minecraft) aplica na hora.

Estado de UI: struct raiz `App` (`crates/gui/src/app/mod.rs`) guarda `Paths`,
`Settings`, contas/instâncias carregadas, seleções, canais dos jobs em
andamento e as traduções do idioma ativo.

## 7. Dependências atuais

Workspace em camadas: `fogueira-base` (paths, erros, i18n, HTTP, logging),
`fogueira-fogo` (linguagem), `fogueira-core` (domínio; reexporta as duas) e
`fogueira` (GUI iced). Dependências externas: `serde`, `serde_json`, `uuid`,
`md-5`, `sha1`, `sha2`, `directories`, `zip`, `flate2`, `tar`, `iced` (GUI).
O transporte HTTP padrão é o `curl` do sistema (`http::CurlClient`, sem build
scripts); `reqwest` bloqueante fica atrás da feature `reqwest` propagada do
core para a base. Faixas de
versão são próprias (`content/version_range.rs`, estilo Maven + `~`/`^`).
Dependências comentadas no `Cargo.toml` da raiz (`tracing`, `tokio`,
`anyhow`, `semver`) seguem **não ativadas** — só entram quando um uso real
pedir. Build multiplataforma via `build.ps1` (ícone `fire_icon` embutido,
`LICENSES.md` regenerado, saídas em `dist/`); comandos em
[`AGENTS.md`](../AGENTS.md) §Comandos — dono único dos comandos.
