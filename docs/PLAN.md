# Fogueira — Plano do Projeto

> Documento de referência para desenvolvimento em múltiplas sessões.
> Última atualização: 2026-12-09 (Fogo implementado; modelo de drivers por capacidade).

## 1. Visão

**Fogueira** é um launcher de Minecraft escrito em **Rust**, com GUI nativa
leve (sem Electron/webview), voltado para **contas offline** (cracked), com
foco em:

- Gerenciamento de **instâncias** isoladas (versão + loader + mods + mundo).
- **Mods, modpacks, resource packs (texturas) e shaders**: buscar, instalar,
  atualizar, excluir, desativar e "inicialização compatível".
- **Download automático da JVM** mais adequada e **performática** para cada versão.
- **Skins e capas** para contas offline.
- Inspiração de UX no **SKLauncher**.

### Objetivos

1. Simples de usar, leve e rápido de abrir.
2. Tudo em Rust; um único binário (com GUI opcional via features).
3. Núcleo de domínio testável sem GUI (headless).
4. Baixar apenas arquivos oficiais (Mojang/piston) e de fontes públicas
   (Modrinth/CurseForge). Nunca redistribuir o jogo.

### Não-objetivos (por agora)

- Contas Microsoft/online e Realms (arquitetura deve permitir no futuro).
- Servidores multiplayer próprios.
- Suporte a macOS diferencial (código deve compilar, foco Windows/Linux).

## 2. Decisões técnicas

| Área        | Escolha                          | Motivo |
|-------------|----------------------------------|--------|
| Linguagem   | Rust 2024                        | Segurança, performance, binário único. |
| GUI         | `iced` 0.13                      | Declarativa, puro Rust, tema escuro, sem webview. |
| Async       | `tokio` (rt-multi-thread)        | Downloads/concorrência no núcleo. |
| HTTP        | `curl` do sistema; `reqwest` opcional | Sem build scripts por padrão; TLS do SO. |
| JSON        | `serde`/`serde_json`             | Manifestos e configs. |
| Drivers     | **Fogo** (`.f`, ver `docs/FOGO.md`) | Todo o que varia (fontes, loaders, runtimes) é descrito em linguagem própria; o Rust executa o que não muda. |
| Arquivos    | `zip`, `tar`, `flate2`           | Jars, modpacks `.mrpack`, JVM `.zip`. |
| Hash        | `sha1`, `sha2`                   | Verificação de downloads (Mojang usa SHA-1). |
| Erros       | `thiserror` (core) / `anyhow` (borda) | Erros tipados no domínio. |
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
  validar compatibilidade por versão de MC.
- **OpenJ9 (Semeru):** disponível como opção para quem prioriza RAM, mas
  **não** é o padrão (throughput menor).
- **jlink:** é sobre **tamanho**, não desempenho; fora do escopo por ora.

Além da distribuição, o desempenho depende das flags da JVM. O launcher deve
gerar flags de GC/pause sensatas (estilo **Aikar's flags**) em função da
memória alocada, e permitir override por instância:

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

### 3.2 Árvore de módulos planejada (`crates/core/src`)

```
lib.rs
error.rs                 # FogueiraError + Result  (FEITO)
paths.rs                 # layout de diretórios       (FEITO)
settings.rs              # preferências globais       (FEITO)
accounts.rs              # contas offline + UUID      (FEITO)
instance.rs              # metadados de instância     (FEITO)
http.rs                  # cliente HTTP, retry, cache, download com progresso
util/
  hash.rs                # verificação sha1/sha2
  archive.rs             # zip/tar: extrair, ler arquivo de dentro
  version_range.rs       # parser/avaliador de faixas Maven (ex.: [1.20,1.21))
minecraft/
  manifest.rs            # version_manifest_v2, VersionJson, AssetIndex
  rules.rs               # avaliação de `rules` (os/arch/features)
  library.rs             # coordenadas Maven -> caminho/URL
  assets.rs              # índice de assets + objects
  install.rs             # resolver + baixar client jar/libraries/assets
  args.rs                # substituição de placeholders
  launch.rs              # montar comando e spawnar processo
java/
  provider.rs            # provedores de JVM (migrável p/ driver `runtime`)
  manager.rs             # selecionar/baixar/extrair/validar JVM
  version.rs             # feature/major por versão do MC
loaders/
  mod.rs                 # dispatch por capacidade `loader`
  plan.rs                # executa LoaderPlan (download, merge, processors)
  install.rs             # aplica plano a uma versão/instância
  # especificidades por loader vivem nos drivers .f (assets/loaders/*.f)
content/
  kind.rs                # Mod | ResourcePack | Shader | Modpack
  metadata.rs            # fabric.mod.json, quilt.mod.json, mods.toml
  scan.rs                # varrer diretórios da instância
  manage.rs              # excluir / desativar / reativar
  update.rs              # checar atualizações
  compat.rs              # "inicialização compatível"
  index.rs               # índice persistido (proveniência de cada arquivo)
drivers/                 # (planejado) DriverRegistry por capacidade
  mod.rs                 # carrega .f embutidos + usuário, indexa por id/capacidade
  source.rs              # capacidade source  (hoje em sources/runtime.rs)
  loader.rs              # capacidade loader  -> LoaderPlan
  runtime.rs             # capacidade runtime -> RuntimePlan
sources/
  mod.rs                 # tipos normalizados + trait ModSource
  runtime.rs             # FogoSource: adapta um módulo .f ao trait ModSource
  # drivers de fonte embutidos: crates/core/assets/sources/*.f
  # drivers do usuário/overrides: <root>/sources/*.f
fogo/                    # sub-linguagem "Fogo" (FEITO; ver docs/FOGO.md)
  mod.rs                 # FogoModule: carregar .f e chamar funções do contrato
  lexer.rs               # tokens + linha/coluna
  ast.rs                 # nós de expressão/statement
  parser.rs              # recursive descent + Pratt
  value.rs               # Value, truthiness, igualdade, conversões
  interp.rs              # avaliador tree-walking + escopos + limites
  stdlib.rs              # http/json/env/str/log/...
  error.rs               # FogoError com posição
modpack/
  mrpack.rs              # instalar .mrpack
skins/
  store.rs               # skins/capas locais por conta
  server.rs              # servidor local de texturas (Yggdrasil-like)
  injector.rs            # authlib-injector (download + -javaagent)
auth/
  offline.rs             # token/UUID offline para o launch
```

### 3.3 Árvore da GUI (`crates/gui/src`)

```
main.rs                  # bootstrap iced + ícone/portátil (FEITO)
app.rs                   # estado raiz + abas
runtime.rs               # runtime tokio + ponte de eventos -> UI
theme.rs                 # cores/estilo
ui/
  sidebar.rs             # navegação (Início, Instâncias, Explorar, Skins, Config)
  accounts.rs            # criar/selecionar conta offline
  instances.rs           # lista/criar instâncias
  instance_detail.rs     # detalhe da instância + botão Jogar + console/logs
  browse.rs              # buscar/instalar mods/modpacks/texturas/shaders
  content.rs             # conteúdo instalado: excluir/desativar/atualizar/compat
  settings.rs            # memória, Java, pasta de dados, idioma
  skin.rs                # editor de skin/capa + preview
  widgets/
    mod_card.rs
    progress.rs
```

### 3.4 Modelo de concorrência

- **UI (iced):** thread principal; re-renderiza por mensagens/tick (250 ms).
- **Runtime tokio:** jobs de rede/disco (download, install, hash, scan).
- **Comunicação:** canais (`tokio::sync::mpsc` ou `std::sync::mpsc`) enviando
  `Event { job_id, progress, message }` para a UI; `ctx.request_repaint()`
  após eventos para acordar a GUI.
- **Comandos:** a UI dispara `Command` (ex.: `InstallVersion { .. }`,
  `LaunchInstance { .. }`) para um `JobRunner` no core/GUI.

## 4. Layout de dados em disco

Raiz: `ProjectDirs` (Windows: `%APPDATA%\Fogueira\...`) ou `FOGUEIRA_HOME`.

```
<root>/
  settings.json
  accounts.json
  users/<owner>/
    instances/<uuid>/
      instance.json          # Instance (dono, versão, loader, configs próprias)
      minecraft/             # game dir isolado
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
```

## 5. Subsistemas

### 5.1 Contas offline (FEITO parcial)

- Nome 3–16 chars `[A-Za-z0-9_]`.
- UUID = `UUID.nameUUIDFromBytes("OfflinePlayer:<nome>")` (MD5, versão 3,
  variante RFC 4122). Já implementado em `accounts::offline_uuid` e testado.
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
   (`users/<owner>/instances/<uuid>/versions/<id>/<id>.jar`, plano
   `<id>.json` idem); libraries/assets continuam caches compartilhados.
6. Verificação por SHA-1 e tamanho; pular o que já existe e está válido.
7. Progresso agregado (bytes baixados / total, itens concluídos).

Observação: downloads idempotentes e retomáveis; usar `cache/` para `.part`.

### 5.3 Launch vanilla

1. Garantir versão instalada + JVM + (loader, se houver).
2. **Classpath:** libs aplicáveis (paths Maven) + client jar. No Windows,
   separador `;` (else `:`).
3. **Natives:** extrair para `<instance>/minecraft/natives/` e passar
   `-Djava.library.path=...`.
4. **JVM args:** `arguments.jvm` (resolver rules e placeholders) +
   `-Xms/-Xmx` + `-Djava.library.path` + `-cp` + `-Dminecraft.launcher.*`
   (`version`, `brand`) + `-javaagent` do authlib-injector (skins).
5. **Game args:** `arguments.game` substituindo:
   `${auth_player_name}`, `${version_name}`, `${game_directory}`,
   `${assets_root}`, `${assets_index_name}`, `${auth_uuid}`,
   `${auth_access_token}`, `${user_type}`, `${version_type}`,
   `${clientid}`, `${auth_xuid}`, mais `--width`, `--height`.
6. **Spawn:** `tokio::process::Command`, capturar stdout/stderr e emendar no
   console da UI (streaming). Registrar código de saída.
7. Suportar `--versionType` e conta offline corretamente (legacy).

### 5.4 Loaders (drivers `loader` via Fogo)

Loaders são **drivers Fogo** (capacidade `loader`) que devolvem um **plano
declarativo**; o núcleo executa a mecânica estável. Contrato em
[`docs/FOGO.md`](FOGO.md) §6.3. Cada driver implementa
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

- `Instance { id, name, game_version, loader, memory_max_mb, java_major_override, owner, java_path }`.
- Escopo por usuário: as instâncias vivem em
  `users/<owner>/instances/<uuid>/` (owner = conta ativa); a GUI lista apenas
  as do usuário ativo e cada instância guarda suas próprias configs
  (memória, Java) em `instance.json`.
- Diretórios: `users/<owner>/instances/<uuid>/minecraft/{mods,resourcepacks,shaderpacks,...}`.
- `Instance::new(name, game_version, owner)`, `load(paths, owner, id)`, `save`
  e helpers de diretório já existem.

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
4. **Inicialização compatível** ("compatible init") — antes de jogar, ler o
   metadado de cada mod e desativar os incompatíveis com a versão/loader
   atuais (e dependências ausentes). Reativar depois via UI.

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

`util/version_range.rs` implementa faixas estilo Maven
(`[1.20,1.21)`, `>=1.20 <1.21`, `1.20.x`, `*`).

### 5.7 Drivers via **Fogo** (tudo que varia)

**Princípio:** o núcleo Rust gerencia o que **não muda** (estado, arquivos,
hashes, classpath, launch, UI); tudo que é **externo e mutável** vira um driver
`.f` que devolve **dados/planos declarativos**. O Rust não conhece endpoints nem
formatos específicos: carrega o driver, chama a função da capacidade e executa a
mecânica estável. Especificação/contratos em [`docs/FOGO.md`](FOGO.md) §6.

| Capacidade | Driver | O que o `.f` descreve | O Rust executa |
|------------|--------|-----------------------|----------------|
| `source`   | Modrinth, CurseForge | busca/projeto/versões/arquivos | baixar/instalar conteúdo |
| `loader`   | Fabric, Quilt, Forge, NeoForge | versões + plano (libs/files/processors/args) | merge de version JSON, download, processors, launch |
| `runtime`  | Temurin, GraalVM, OpenJ9 | versões de JVM + URLs | baixar/extrair/selecionar `java` |
| `game`     | manifesto Mojang | lista/JSON de versões | instalar/lançar |

Assim, mesmo um launcher antigo suporta fontes/instaladores novos só trocando o
`.f`, sem recompilar.

#### Onde ficam os drivers

- **Embutidos (padrão):** `crates/core/assets/sources/*.f`
  (`modrinth.f`, `curseforge.f`); futuros `assets/loaders/*.f`,
  `assets/runtimes/*.f`. Incorporados com `include_str!`.
- **Do usuário (extras/overrides):** `<root>/sources/*.f` (e futuros
  `<root>/loaders/*.f`, ...). Um driver com o mesmo `id` (em `meta()`)
  sobrescreve o embutido — corrigir/adicionar sem recompilar.
- **Segredos:** nunca no `.f`; usar `env.get("FOGUEIRA_...")` (só envs com esse
  prefixo são expostas).

#### Contrato por capacidade (ver `docs/FOGO.md` §6)

```lua
-- meta() (obrigatória em todo driver)
function meta() -> { api=1, id, name, capabilities, kinds? } end

-- capacidade source (implementada)
function search(ctx) -> { total, items } end
function project(ctx) -> project end
function versions(ctx) -> [version] end
function hash_lookup(ctx) -> version | nil end   -- opcional
function download(ctx) -> { url, headers? } end  -- opcional

-- capacidade loader (contrato definido)
function loader_versions(ctx) -> [ { version_id, stable? } ] end
function loader_plan(ctx) -> plan end            -- libs/files/processors/args

-- capacidade runtime (contrato definido)
function runtime_versions(ctx) -> [ { id, version, url, os, arch, ... } ] end
```

`ctx` carrega entradas normalizadas por capacidade (source: query, kind,
game_version, loader, sort, limit, offset, project_id, sha1; loader:
game_version, loader_version; runtime: os, arch, major). O driver pode fazer HTTP
(`http.request`), ler JSON (`json.parse`/`encode`), usar `str.*`, `push`, `len`.
Isso cobre Modrinth (facets) e CurseForge (query params + mapa de ids + header de
API key) **sem nenhum código por fonte no Rust**; loaders/runtimes só devolvem
planos.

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

// capacidades loader/runtime (planejadas)
pub struct LoaderPlan { inherits_from, main_class?, version_json?, libraries, files, processors, args }
pub struct RuntimePlan { id, version, os, arch, url, sha256?, size?, archive }
```

- `FogoSource` implementa `ModSource` chamando o `FogoModule` correspondente e
  convertendo `Value` ↔ tipos normalizados (feito). `FogoLoader`/`FogoRuntime`
  farão o mesmo devolvendo `LoaderPlan`/`RuntimePlan`.
- `DriverRegistry` (planejado) carrega embutidos + `<root>/*/*.f`, remove
  duplicados por `id` e indexa por **capacidade**. Hoje, `sources` carrega os
  drivers de fonte.

#### Tipos normalizados (independentes de fonte)

```rust
enum ContentKind { Mod, ResourcePack, Shader, ModPack, Datapack, World }

struct SearchQuery { text, kind, game_version, loader, sort, limit, offset }
struct SearchHit   { id, name, description, author, icon, downloads, kind }
struct ProjectVersion { id, name, game_versions, loaders, release_type, dependencies, files }
struct VersionFile { url, filename, sha1, sha512, size, primary }
```

A UI só conhece esses tipos. Instalar = pegar `VersionFile.url` (ou resolver
via capability `download`) e salvar em `mods/`, `resourcepacks/`, etc.

#### Linguagem Fogo (resumo; detalhes em `docs/FOGO.md`)

- Lua-like: blocos `... end`, `nil`, `..`, `local`, `function`; Python-like:
  listas/mapas, índices base 0, `and/or/not`.
- Valores: nil, bool, number(f64), string, list, map, function (closures).
- Biblioteca: `http`, `json`, `env`, `url`, `str`, `len`, `type`, `push`,
  `keys`, `range`, `log`, `error`, `assert`.
- Interpretação **tree-walking** (sem bytecode) com limites de passos/recursão
  e sandbox (só `http(s)`, sem arquivos/processos).

**CurseForge:** requer `x-api-key` via `env.get("FOGUEIRA_CURSEFORGE_API_KEY")`.
Alguns arquivos vêm com `downloadUrl` nulo (distribuição restrita) — tratar como
erro amigável. Respeitar termos/rate limit.

As capacidades (`ModSource`, futuros `Loader`/`Runtime`) são a única costura que o
resto do código conhece.

### 5.8 Modpacks

- Formato **`.mrpack`** (Modrinth): zip com `modrinth.index.json`
  (`files[]` com `path`, `downloads[]`, `hashes`, `env`) + `overrides/`.
- Instalar: criar instância, ler `dependencies` (`minecraft`,
  `fabric-loader`/`forge`/`neoforge`/`quilt-loader`) para definir loader,
  instalar loader, baixar `files`, extrair `overrides` e `client-overrides`.
- Instancias importadas mantêm link para atualização do modpack (futuro).

### 5.9 Skins e capas (contas offline)

O cliente vanilla busca skins em servidores Mojang por UUID. Para contas
offline exibirem skins/capas próprias:

- Abordagem planejada: **servidor local de texturas** compatível com o
  protocolo de perfil (Yggdrasil/skin) + **authlib-injector** como
  `-javaagent` apontando para esse servidor local.
  - `skins/store.rs`: armazena `skin.png`/`cape.png` por conta; valida
    dimensões (skin 64×64/64×32; capa 64×32 ou 22×17 legado, etc.).
  - `skins/server.rs`: HTTP local servindo texturas e um perfil por conta.
  - `skins/injector.rs`: baixar `authlib-injector.jar` e adicionar
    `-javaagent:authlib-injector.jar=<url-do-servidor>` aos JVM args.
- UI: `ui/skin.rs` — upload de arquivo, preview 2D e (se viável) 3D via
  malha no iced; aplicar/remover por conta.
- Fallback: se a injeção estiver desligada, o jogo roda sem skin custom.

## 6. GUI / UX (inspirada no SKLauncher)

- **Barra lateral:** Início, Instâncias, Explorar, Skins, Configurações.
- **Início:** conta ativa, instância selecionada, botão **Jogar**, progresso.
- **Instâncias:** cards; criar (nome, versão, loader); duplicar; abrir pasta.
- **Detalhe da instância:** botão Jogar, RAM, versão/loader, abas de conteúdo
  (Mods / Texturas / Shaders / Modpacks), console/logs, "inicialização
  compatível", "checar atualizações".
- **Explorar:** busca por tipo, filtros (loader, versão), instalar em qual
  instância; cartões com ícone, descrição, botão instalar.
- **Conteúdo instalado:** alternar ativo/desativado, excluir, atualizar;
  estado visual de "desativado/incompatível".
- **Configurações:** memória (min/max), provedor/versão de Java, pasta de
  dados, idioma, fechar ao jogar, chave da CurseForge (opcional).

Estado de UI: struct raiz `FogueiraApp` guarda `Paths`, `Settings`,
`AccountStore`, lista de `Instance`, jobs em andamento e fila de eventos.

## 7. Dependências por fase

Já no workspace: `serde`, `serde_json`, `thiserror`, `uuid`, `md-5`,
`directories`, `iced`.

Ativar quando a fase começar (comentadas no `Cargo.toml`):

- Fase 1 (feita): `sha1`, `sha2`, `zip`, `flate2` ativos; `tokio` e `tracing`
  pendentes; `reqwest` opcional já implementado via feature `reqwest`.
- Fase 2 (feita): `tar` ativo (extração de `.tar.gz`), `sha2` ativo.
- Fase 3 (loaders/modpacks): `zip`, `tar` já ativos.
- Fase 4 (Fogo): **implementada**; transporte HTTP padrão é `curl` do sistema
  (`http::CurlClient`, sem build scripts), `reqwest` atrás da feature `reqwest`.
- Sempre: `semver` para avaliação de ranges (ou implementar em
  `util/version_range.rs`).

## 8. Roadmap (fases)

> Princípio: tudo que **varia** (fontes, loaders, runtimes) é driver `.f`; o
> núcleo Rust executa o que **não muda**.

### Fase -1 — Extensão da linguagem Fogo (capacidades futuras)

- [ ] Estender os contratos em `docs/FOGO.md` §6 (capacidades `source`, `loader`, `runtime`, `game`) para as que ainda faltam (ex.: shader, modpack, skins, provedores de JVM).
- [ ] Estender a stdlib/biblioteca padrão do Fogo conforme a nova linguagem exigir.
- [ ] Cada nova capacidade vira um driver `.f` + adaptador de costura no núcleo (mesmo padrão das existentes).
- **DoD:** novas capacidades documentadas em `docs/FOGO.md` e expressáveis sem mudança no núcleo além da costura.

### Fase 0 — Esqueleto ✅
- [x] Workspace core + gui.
- [x] `paths`, `error`, `settings`, `accounts` (UUID offline), `instance`.
- [x] GUI mínima compilando (iced 0.13).
- [x] `AGENTS.md` + este plano.

### Fase 1 — Vanilla: instalar e jogar (offline)
- [x] `http.rs` (cliente + download binário com verificação SHA-1).
- [x] `minecraft/manifest.rs` + modelos serde (manifesto v2 e version JSON).
- [x] Libraries e assets (download com SHA-1).
- [x] Avaliação de `rules` (os/arch/features).
- [x] Extração de natives (classifiers) para a instância.
- [x] Instalação (download client/libraries/assets) idempotente.
- [x] `launch.rs`: classpath, args (jvm/game) e spawn com streaming de log.
- [x] GUI: criar instância vanilla, botão Jogar, console.
- **DoD:** abrir um mundo numa instância vanilla com conta offline
  (validação end-to-end pendente).

### Fase 2 — JVM automática (desempenho) ✅ (implementação)
- [x] Driver `runtime` (`.f`): `temurin.f` com `runtime_versions` (Adoptium).
- [x] `java/manager.rs`: seleção por `javaVersion.majorVersion`, download,
      extração (zip/tar.gz), validação SHA-256; executa `RuntimePlan`.
- [x] Flags de GC estilo Aikar's conforme memória; override por instância
      (`java_path`, `java_major_override`, memória própria).
- [x] Preferência de provedor (`settings.java_provider`); override manual
      (`settings.java_override` / `instance.java_path`).
- **DoD:** usuário sem Java instalado joga com a JVM de maior desempenho
  (validação end-to-end pendente).

### Fase 3 — Loaders (drivers `loader`)
- [ ] `drivers/loader.rs`: `FogoLoader` → `LoaderPlan`.
- [ ] `loaders/plan.rs`: merge (`inheritsFrom`), download, classpath, processors.
- [ ] Drivers `.f`: `fabric.f`, `quilt.f`, `forge.f`, `neoforge.f`.
- [ ] Executor de `processors` do Forge/NeoForge com a JVM gerenciada.
- **DoD:** instância Fabric/Forge inicia com loader, sem código por loader no
  núcleo.

### Fase 4 — Fontes e busca (Fogo) — núcleo ✅ / UI pendente
- [x] `fogo/`: lexer, parser, AST, avaliador tree-walking, stdlib.
- [x] `http.rs`: `CurlClient` (padrão) + `ReqwestClient` (feature).
- [x] `sources/runtime.rs`: `FogoSource` (adapta `.f` ao trait `ModSource`).
- [x] `modrinth.f` (funcional) e `curseforge.f` (rascunho).
- [x] Testes do interpretador + driver Modrinth (mock HTTP).
- [ ] `DriverRegistry` (embutidos + `<root>/sources/*.f`).
- [ ] GUI Explorar + instalar mod/resourcepack/shader em instância.
- **DoD:** buscar/instalar mod do Modrinth sem código específico de fonte no Rust.

### Fase 5 — Gestão de conteúdo
- [ ] `content/metadata.rs` (loader/versão via drivers).
- [ ] `scan.rs` + `index.rs` (proveniência).
- [ ] Excluir / desativar (`.disabled`) / reativar.
- [ ] Checar atualizações.
- [ ] "Inicialização compatível" (desativar incompatíveis).
- **DoD:** abas de conteúdo com todas as operações.

### Fase 6 — Modpacks
- [ ] Importar `.mrpack` (loader + files + overrides).
- [ ] Atualizar modpack (futuro).
- **DoD:** instalar um modpack do Modrinth e jogar.

### Fase 7 — Skins e capas
- [ ] Armazenamento/validação de skins/capas.
- [ ] Servidor local de texturas + authlib-injector.
- [ ] Editor/preview na UI.
- **DoD:** skin custom aparece no jogo offline.

### Fase 8 — Polimento
- [ ] Temas/ícones, i18n, atalhos, empacotamento (instalador).
- [ ] Testes de integração headless (CLI interna só para testes).
- [ ] Telemetria local de logs (básico feito: arquivo por sessão em
      `logs/`, espelho do console) e tratamento de erro amigável.

## 9. Convenções de código

- Núcleo **sem** dependência de GUI.
- Nomes de código em **inglês**; comentários/docs/UI em **português**.
- Erros: `thiserror` no core; `anyhow` só nas bordas (GUI/CLI).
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
```

## 11. Riscos e questões abertas

1. **"Forge" como fonte:** Forge não é repositório de mods. Drivers Fogo:
   `curseforge.f` cobre o ecossistema Forge (precisa API key) e `modrinth.f`
   é o principal. Adicionar outra fonte = escrever um novo `.f` de capacidade
   `source`. Loaders (Fabric/Quilt/Forge/NeoForge) são drivers de capacidade
   `loader` que devolvem planos; o núcleo executa a mecânica estável (merge,
   classpath, processors).
2. **JVM:** meta é **desempenho máximo** (resolvido). Padrão Temurin/HotSpot +
   flags de GC estilo Aikar's; OpenJ9/GraalVM como opção. Validar flags por
   versão de Java.
3. **Forge/NeoForge:** os `processors` exigem execução com a JVM gerenciada.
   O driver devolve o plano; o núcleo roda os processors (mecânica estável).
   Testar em várias versões.
4. **CurseForge** tem termos/limites de API; manter opcional.
5. **Skins offline** dependem de authlib-injector/servidor local; validar em
   versões recentes e com loaders.
6. **Legal/EULA:** baixar apenas arquivos oficiais; não redistribuir.
7. **Assets:** grande volume; prever retomada, cache e paralelismo moderado.

## 12. Como retomar (próxima sessão)

1. Leia `AGENTS.md` e este `PLAN.md`. Para drivers/capacidades, leia
   [`docs/FOGO.md`](FOGO.md).
2. Rode `cargo check --workspace` e `cargo test --workspace`.
3. Escolha a próxima fase não concluída (seção 8) e marque no roadmap.
4. Siga o layout de módulos da seção 3.2/3.3 ao criar arquivos.
5. Ao introduzir dependências, descomente-as no `Cargo.toml` do workspace e
   adicione via `workspace = true` no crate correspondente.
6. Ao alterar contratos/dependências de drivers, atualize `docs/FOGO.md`
   (contratos por capacidade) e este roadmap.
