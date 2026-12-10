# Fogueira — Plano do Projeto

> Documento de referência para desenvolvimento em múltiplas sessões.
> Última atualização: 2026-12-09 (FINAL STEP — release 0.1.0: auditoria
> completa de segurança/coerência/portabilidade e polimento final; ver
> §8 "FINAL STEP"; **correção pós-release do `--proto` do curl e do
> legado pré-1.13 no `mojang.f`** logo abaixo). Correções anteriores:
> i18n completa de erros do
> núcleo, traversal/proveniência em conteúdo, drenos de jobs da GUI e
> estado consistente; skins removidas do plano; docs Fogo só com
> launcher/linguagem/contratos por capacidade.
>
> **Fonte única de status/roadmap/arquitetura.** O `AGENTS.md` só aponta
> para cá; histórico narrado fica em `docs/SESSIONS/`.

## 1. Visão

**Fogueira** é um launcher de Minecraft escrito em **Rust**, com GUI nativa
leve (sem Electron/webview), voltado para **contas offline** (cracked), com
foco em:

- Gerenciamento de **instâncias** isoladas (versão + loader + mods + mundo).
- **Mods, modpacks, resource packs (texturas) e shaders**: buscar, instalar,
  atualizar, excluir, desativar e "inicialização compatível".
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
| GUI         | `iced` 0.13                      | Declarativa, puro Rust, tema escuro, sem webview. |
| Async       | `std::thread` + `mpsc`           | Jobs/downloads na GUI e no núcleo; o Fogo é `Rc` (não-`Send`). |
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

### 3.2 Árvore de módulos (`crates/core/src`) — estado atual

```
lib.rs
error.rs                 # FogueiraError + Result
paths.rs                 # layout de diretórios (raiz portátil/ProjectDirs/FOGUEIRA_HOME)
boot.rs                  # ensure_defaults: semeia drivers, idiomas e settings.json (só onde faltam)
settings.rs              # preferências globais (settings.json)
accounts.rs              # contas offline + UUID (OfflinePlayer:<nome>)
instance.rs              # Instance + LoaderRef opaca (kind:version)
logging.rs               # logs/fogueira-<sessão>.log + espelho fogueira.log (32 arqs/10 MB)
util.rs                  # filter_version_ids (busca por trecho)
drivers.rs               # DriverRegistry genérico (só lê do disco) + tabela de seed do boot
languages.rs             # enum Language/Text sobre os languages/*.json (base em disco, convertidos p/ mapa)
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
  stdlib.rs              # http/json/env/url/str/archive + utilidades
  error.rs               # FogoError com posição
sources/
  mod.rs                 # tipos normalizados + trait ModSource + ContentKind
  runtime.rs             # FogoSource: adapta driver `source` ao trait
minecraft/
  game.rs                # FogoGame (capacidade `game`) -> GamePlan; pack_format_max
  install.rs             # executa plano: client/libraries/assets/natives (SHA-1, paralelo)
  launch.rs              # classpath/args/spawn com streaming
java/
  runtime.rs             # FogoRuntime (capacidade `runtime`) -> candidatos
  manager.rs             # selecionar/baixar/extrair/validar JVM (SHA-256) + flags Aikar
loaders/
  mod.rs                 # FogoLoader (capacidade `loader`) -> LoaderPlan, ContentPaths
  plan.rs                # executor: libraries/files/processors (client), merge no launch
content/
  mod.rs                 # install_content_file + install_modpack (.mrpack)
  metadata.rs            # metadados de formatos públicos (fabric/quilt/mods.toml/pack.mcmeta)
  scan.rs                # varrer diretórios da instância
  index.rs               # .fogueira-content.json (proveniência)
  manage.rs              # toggle (.disabled) / excluir
  compat.rs              # inicialização compatível (só via Jogar seguro)
  version_range.rs       # faixas estilo Maven
assets/                  # defaults SOMENTE para o boot semear em disco
  sources/*.f  loaders/*.f  runtimes/*.f  games/*.f  languages/*.json
```

Futuro (não implementado): `auth/` online — ver roadmap.

### 3.3 Árvore da GUI (`crates/gui/src`) — estado atual

```
main.rs                  # bootstrap iced, ícone procedural, exe único/portátil
app/
  mod.rs                 # App, Page, Message, Default, helpers (log/tr/say), subscription
  manage.rs              # contas (criar/ativar/excluir) + instância (salvar/excluir)
  play.rs                # pipeline Jogar/Jogar seguro em thread + dreno do console
  fetch.rs               # jobs de listas/busca (versões do jogo/loader, search, versões do projeto)
  content_jobs.rs        # jobs de conteúdo (instalar .mrpack/arquivo, scan, atualizar)
  update.rs              # update() — roteamento de mensagens
  view.rs                # view() — header, navegação lateral, rodapé
ui/
  home.rs                # conta/instância ativa, Jogar / Jogar seguro / Parar
  instances.rs           # criar/listar/editar instância (+ seletores)
  account.rs             # contas offline
  settings.rs            # idioma (seletor), provedor Java, memória global
  explore.rs             # fontes/tipos do registro, busca, versões, instalar
  content.rs             # conteúdo instalado: ativar/desativar, atualizar, excluir
  console.rs             # console + arquivo de log (limpar / abrir pasta)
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

- **UI (iced):** thread principal; re-renderiza por mensagens/tick (250 ms).
- **Jobs:** `std::thread` + `std::sync::mpsc` por operação (instalar, buscar,
  escanear...) — o Fogo é `Rc` (não-`Send`), então cada job monta seu
  `DriverRegistry`. Paralelismo interno de downloads usa `thread::scope`.
- **Comunicação:** canais `std::sync::mpsc` (`InstallEvent`/`ContentEvent`,
  receivers vários) drenados a cada `Tick`; o núcleo recebe progresso como
  `Fn(String)` já traduzido.

## 4. Layout de dados em disco

Raiz (portátil padrão): pasta `fogueira/` ao lado do exe — tudo fica nela,
inclusive o temp HTTP (`cache/http-tmp`); nenhum caminho absoluto é
persistido por padrão. Fora do modo portátil (`FOGUEIRA_NO_PORTABLE=1`,
modo dev): `FOGUEIRA_HOME` ou `ProjectDirs`
(Windows: `%APPDATA%\Fogueira\...`).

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
  sources/                 # drivers .f de fontes (semeados no boot)
  loaders/                 # drivers .f de loaders
  runtimes/                # drivers .f de runtimes JVM
  games/                   # drivers .f de jogo
  languages/               # idiomas da UI (english.json padrão, pt-BR, ...)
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
   (`version`, `brand`).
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
4. **Inicialização compatível** ("compatible init", **opt-in** pelo botão
   "Jogar seguro" — nunca automática no jogar normal) — ler o metadado de
   cada mod e desativar os incompatíveis com a versão/loader atuais (e
   dependências ausentes). Reativar depois via UI.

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

### 5.7 Drivers via **Fogo** (tudo que varia)

**Princípio:** o núcleo Rust gerencia o que **não muda** (estado, arquivos,
hashes, classpath, launch, UI); tudo que é **externo e mutável** vira um driver
`.f` que devolve **dados/planos declarativos**. O Rust não conhece endpoints nem
formatos específicos: carrega o driver, chama a função da capacidade e executa a
mecânica estável. Especificação/contratos em [`docs/FOGO.md`](FOGO.md) §6.

| Capacidade | Driver | O que o `.f` descreve | O Rust executa |
|------------|--------|-----------------------|----------------|
| `source`   | Modrinth | busca/projeto/versões/arquivos | baixar/instalar conteúdo |
| `loader`   | Fabric, Quilt, Forge, NeoForge | versões + plano (libs/files/processors/args) | merge de version JSON, download, processors, launch |
| `runtime`  | Temurin, GraalVM, OpenJ9 | versões de JVM + URLs | baixar/extrair/selecionar `java` |
| `game`     | manifesto Mojang | lista/JSON de versões | instalar/lançar |

Assim, mesmo um launcher antigo suporta fontes/instaladores novos só trocando o
`.f`, sem recompilar.

#### Onde ficam os drivers

- **Boot semeia (padrão):** o executável escreve os `.f` default daquela
  versão do build em `<raiz>/sources/*.f` (+ `loaders/`, `runtimes/`,
  `games/`, `languages/` e o `settings.json` padrão) só onde faltarem; o
  runtime só lê do disco. Regra única: padrão/embutido = semeado no boot
  (drivers, configurações padrão e idiomas).
- **Do usuário (extras/overrides):** `<root>/sources/*.f` (e irmãos
  `loaders/`, `runtimes/`, `games/`). Um driver com o mesmo `id` (em `meta()`)
  sobrescreve o anterior — corrigir/adicionar sem recompilar.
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
-- download(ctx): reservado, NÃO chamado pelo host na 0.1.0 (usa files[].url)

-- capacidade loader (implementada)
function loader_versions(ctx) -> [ { version_id, stable? } ] end
function loader_plan(ctx) -> plan end            -- libs/files/processors/args
function content_paths(ctx) -> pastas end        -- opcional
function loader_dep_id(ctx) -> string end        -- opcional (compat init)

-- capacidade runtime (implementada)
function runtime_versions(ctx) -> [ { id, version, url, os, arch, ... } ] end

-- capacidade game (implementada)
function game_versions(ctx) -> [ { id, type, url, sha1? } ] end
function game_plan(ctx) -> plan end              -- client/libraries/assets/args
function pack_format_max(ctx) -> number|nil end  -- opcional (compat init)
```

`ctx` carrega entradas normalizadas por capacidade (source: query, kind,
game_version, loader, sort, limit, offset, project_id, sha1; loader:
game_version, loader_version; runtime: os, arch, major). O driver pode fazer HTTP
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
  (`<raiz>/{sources,loaders,runtimes,games}/*.f`), remove duplicados por
  `id` (o posterior sobrescreve) e indexa por **capacidade**. O boot semeia
  os defaults antes; o registro nunca lê embutidos.

#### Tipos normalizados (independentes de fonte)

```rust
enum ContentKind { Mod, ResourcePack, Shader, ModPack, Datapack }

struct SearchQuery { text, kind, game_version, loader, sort, limit, offset }
struct SearchHit   { id, name, description, author, icon, downloads, kind }
struct ProjectVersion { id, name, game_versions, loaders, release_type, dependencies, files }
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
  e sandbox (só `http(s)`, sem arquivos/processos).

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
- **Início:** conta ativa, instância selecionada (Java/memória efetivos),
  botões **Jogar**, **Jogar seguro** (compat init opt-in) e **Parar**.
- **Instâncias:** criar (nome, versão via seletor com busca, loader via
  seletor de drivers), selecionar, editar (nome/versão/loader/memória/Java)
  e excluir.
- **Explorar:** fonte e tipos vindos do registro (`meta()`), busca filtrada
  por MC+loader da instância; versões do projeto → instalar em background
  (modpack cria instância nova).
- **Conteúdo instalado:** escanear, ativar/desativar, excluir, atualizar
  (pela proveniência no índice).
- **Configurações:** idioma (seletor — aplica e persiste na hora),
  provedor de Java, memória global.
- **Console:** saída do jogo + ações, caminho do log, limpar/abrir pasta.
- **Sobre:** versão do app e licenças de terceiros (dependências com
  notice obrigatório do `cargo metadata`, em `LICENSES.md`).
- **i18n:** a base são os `languages/*.json` semeados no boot; o núcleo lê
  os arquivos e os converte para `HashMap<languages::Text, String>` (enum
  tipado por local de uso). UI e progresso usam esse mapa; o idioma ativo
  é um id em `settings.json` e o seletor (busca + lista, estilo Minecraft)
  aplica na hora.

Estado de UI: struct raiz `App` (`crates/gui/src/app/mod.rs`) guarda `Paths`,
`Settings`, contas/instâncias carregadas, seleções, canais dos jobs em
andamento e as traduções do idioma ativo.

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
- Sempre: ranges de versão próprios em `content/version_range.rs` (estilo Maven).

## 8. Roadmap (fases)

> Princípio: tudo que **varia** (fontes, loaders, runtimes) é driver `.f`; o
> núcleo Rust executa o que **não muda**. A stdlib do Fogo cresce **sob demanda**
> (funções novas quando um driver precisar), sem fase separada de evolução da
> linguagem.

### Fase 0 — Esqueleto ✅
- [x] Workspace core + gui.
- [x] `paths`, `error`, `settings`, `accounts` (UUID offline), `instance`.
- [x] GUI mínima compilando (iced 0.13).
- [x] `AGENTS.md` + este plano.

### Fase 1 — Vanilla: instalar e jogar (offline)
- [x] `http/` (cliente + download binário com verificação SHA-1).
- [x] Manifesto v2 e version JSON via driver `game` (`mojang.f`) → `GamePlan`.
- [x] Libraries e assets (download com SHA-1).
- [x] Avaliação de `rules` (os/arch/features).
- [x] Extração de natives (classifiers) para a instância.
- [x] Instalação (download client/libraries/assets) idempotente.
- [x] `launch.rs`: classpath, args (jvm/game) e spawn com streaming de log.
- [x] GUI: criar instância vanilla, botão Jogar, console.
- **DoD:** abrir um mundo numa instância vanilla com conta offline ✅
  (validado pelo usuário em 2026-12-09: mundo criado e jogo executado).

### Fase 2 — JVM automática (desempenho) ✅ (implementação)
- [x] Driver `runtime` (`.f`): `temurin.f` com `runtime_versions` (Adoptium).
- [x] `java/manager.rs`: seleção por `javaVersion.majorVersion`, download,
      extração (zip/tar.gz), validação SHA-256; executa `RuntimePlan`.
- [x] Flags de GC estilo Aikar's conforme memória; override por instância
      (`java_path`, `java_major_override`, memória própria).
- [x] Preferência de provedor (`settings.java_provider`); override manual
      (`settings.java_override` / `instance.java_path`).
- **DoD:** usuário sem Java instalado joga com a JVM de maior desempenho ✅
  (validado pelo usuário em 2026-12-09 junto à Fase 1).

### Fase 3 — Loaders (drivers `loader`)
- [x] `loaders/mod.rs`: `FogoLoader` → `LoaderPlan`.
- [x] `loaders/plan.rs`: merge (`inheritsFrom`), download, classpath, processors.
- [x] Drivers `.f`: `fabric.f`, `quilt.f`, `forge.f`, `neoforge.f`.
- [x] Executor de `processors` do Forge/NeoForge com a JVM gerenciada.
- **DoD:** instância Fabric/Forge inicia com loader, sem código por loader no
  núcleo (código pronto; validação ao vivo pendente).

### Fase 3.5 — Drivers de instalação (Minecraft "sabor" X)

Drivers `.f` para as instalações diferentes do Minecraft vanilla
(Fabric, Quilt, Forge, NeoForge), um por sabor, seguindo o contrato
`loader` (§6.3) e o mesmo padrão dos demais drivers (descrevem, núcleo
executa). A stdlib cresce sob demanda quando um driver precisar
(ex.: `archive.json_at` para installers zip do Forge/NeoForge).

- [x] `fabric.f` / `quilt.f`: versões + profile JSON → plano (libs filtradas).
- [x] `forge.f` / `neoforge.f`: installer zip → plano (libs/processors/data).
- [x] Seletor/campo de loader na GUI (criar/editar instância).

### Fase 4 — Fontes e busca (Fogo) ✅
- [x] `fogo/`: lexer, parser, AST, avaliador tree-walking, stdlib.
- [x] `http/`: `CurlClient` (padrão) + `ReqwestClient` (feature).
- [x] `sources/runtime.rs`: `FogoSource` (adapta `.f` ao trait `ModSource`).
- [x] `modrinth.f` (funcional).
- [x] Testes do interpretador + driver Modrinth (mock HTTP).
- [x] `DriverRegistry` (só disco, após o boot semear `<root>/*/*.f`).
- [x] GUI Explorar + instalar mod/resourcepack/shader/modpack em instância
      (destino decidido pelo driver do loader via `content_paths`).
- **DoD:** buscar/instalar mod do Modrinth sem código específico de fonte no Rust.

### Fase 5 — Gestão de conteúdo
- [x] `content/metadata.rs` (loader/versão via drivers).
- [x] `scan.rs` + `index.rs` (proveniência).
- [x] Excluir / desativar (`.disabled`) / reativar.
- [x] Checar atualizações.
- [x] "Inicialização compatível" (desativar incompatíveis).
- **DoD:** abas de conteúdo com todas as operações.

### Fase 6 — Modpacks
- [x] Importar `.mrpack` (loader + files + overrides) — `content::install_modpack`.
- [ ] Atualizar instância importada quando o pack mudar (link de proveniência).
- **DoD:** instalar um modpack do Modrinth e jogar.

### Fase 7 — Polimento
- [x] i18n: UI e progresso do núcleo via `languages/*.json` + seletor de idioma.
- [ ] Temas/ícones, atalhos, empacotamento (instalador).
- [ ] Testes de integração headless (CLI interna só para testes).
- [ ] Telemetria local de logs (básico feito: arquivo por sessão em
      `logs/`, espelho do console) e tratamento de erro amigável.

### FINAL STEP — Release 0.1.0 ✅ (2026-12-09)

Auditoria completa pré-publicação (núcleo, GUI, docs/drivers, segurança e
portabilidade) + polimento final. O projeto está preparado para ser
publicado como **0.1.0**.

- [x] **Licença/publicação:** `LICENSE` (MIT) adicionada; `LICENSES.md`
      com cabeçalho e como regenerar; `README.md` com requisitos
      (portátil, `curl` no PATH, sem Java), build e limitações conhecidas.
- [x] **i18n:** 3 chaves `language_picker.*` que faltavam nos dois JSONs
      (a tela de idioma exibia as chaves cruas); nova chave
      `core.error.runtime_no_checksum` (EN + pt-BR, paridade conferida).
- [x] **HTTP endurecido:** só `http`/`https` absolutos (sem `file://`,
      opções ou espaços), headers sem CRLF, `curl` com
      `--proto`/`--proto-redir =http,https`, `--max-redirs 10` e `--`
      antes da URL — URL vinda de plano/modpack não vira opção do curl.
- [x] **Integridade:** `assetIndex.sha1` propagado do driver `game` e
      conferido em download **e** cache; hash de objeto de asset validado
      como hex (sem panic por fronteira multibyte); download **novo** de
      JVM exige SHA-256 declarado pelo driver (fail-closed);
      `sanitize_id` não produz `..`; `range()` do Fogo com teto de 1M;
      coringa de faixa de versão (`1.x.9`) continua conferindo os
      segmentos seguintes.
- [x] **Portabilidade 100% (padrão):** bootstrap portátil com cópia
      verificada (tamanho + mtime; falha de cópia nunca lança/apaga o exe
      novo), deleção do original feita pela cópia em Rust com retry (sem
      shell/`cmd` interpolado, funciona fora do Windows), flags `=0`/
      `false` desligam os envs; se a cópia falhar, a raiz é a pasta
      `fogueira/` ao lado do exe (via `FOGUEIRA_HOME`), **nunca**
      `ProjectDirs` — salvo `FOGUEIRA_NO_PORTABLE=1` explícito. Temp HTTP
      em `<root>/cache/http-tmp` (nada no temp do sistema). Nenhum caminho
      absoluto persistido por padrão (`java_path`/`java_override` vazios);
      a raiz é recalculada do `current_exe` a cada execução — mover a
      pasta (outro PC/letra de unidade/pendrive) funciona.
- [x] **GUI:** trocar fonte/tipo no Explorar ou instância selecionada
      limpa resultados/versões/conteúdo obsoletos (proveniência certa).
- [x] **Docs coerentes:** árvore §3.3 atualizada (`about`,
      `language_picker`); §2/§5.3 sem `tokio` fantasma; caminho de
      `version_range`; idioma "aplica na hora"; `download(ctx)` marcado
      reservado/não chamado; `world` removido dos kinds documentados.
- [x] **Verificação:** `cargo test --workspace` (42 verdes, 1 live
      ignorado), `clippy --workspace --all-targets`, `fmt --all --check`,
      `check -p fogueira-core --features reqwest`, `build --release` e
      smoke portátil do exe final (pasta temporária: cria `fogueira/`,
      copia a si mesmo, apaga o original, dados só dentro dela).
- Publicar: tag `v0.1.0`, anexar o exe de `target/release` e as notas
  acima (incluir o aviso de apagar `sources/curseforge.f` em raízes
  antigas).

**Limitações conhecidas da 0.1.0** (documentadas, não bloqueantes):

- Forge/NeoForge: executor de `processors` pronto, **sem validação ao
  vivo** contra installers reais — experimental (Fase 3/3.5).
- Hash fail-open residual onde o driver omite checksum: libraries/
  processors de loader e objetos de asset já presentes (mitigado em JVM
  nova, asset index, natives/client com hash). Sandbox Fogo sem
  allowlist de host/IP: driver `.f` é código do usuário (o curl já é
  restrito a http/https). Parser do Fogo sem limite de profundidade de
  aninhamento (driver local malicioso pode travar o processo).
- Exclusões na GUI sem diálogo de confirmação; "Atualizar" assume a
  primeira versão retornada como a mais nova.
- Atualizar instância importada de modpack quando o pack mudar (Fase 6).
- Seed nunca sobrescreve arquivo existente: raiz antiga mantém
  `sources/curseforge.f` semeado até apagar à mão.
- Portabilidade pressupõe: escrita na pasta do exe, `curl` no PATH,
  internet nos primeiros downloads. Caches de driver de GPU/SO e
  preferências do processo do jogo (JVM) ficam fora do controle do app.

### Correção pós-release (2026-12-09) — `--proto` do curl e legado pré-1.13

- [x] **Erro crítico da 0.1.0 (corrigido):** o endurecimento HTTP da
  release montou `--proto`/`--proto-redir` como `=http:https`
  (dois-pontos). A sintaxe do curl é lista separada por **vírgula**
  (`=http,https`); com `:` o curl sai com código 2
  ("unrecognized protocol 'http:https'") em **toda** requisição —
  sintoma visível como erro do driver `mojang`
  (`game_versions`/`game_plan` são o primeiro tráfego de rede), sem
  baixar versões, jogo, JVM ou conteúdo. Corrigido em
  `http/curl.rs` (flags extraídas em `proto_flags()` + teste unitário
  de regressão). O smoke portátil do FINAL STEP só conferiu a
  listagem da pasta — nunca exercitou rede com o exe da release;
  lição registrada na sessão. Verificação ao vivo (rede real,
  `--release` e debug): `game_versions` (931) e `game_plan` para
  26.4/26.4-rc-2/1.21.4/1.20.1/1.16.5/1.12.2/1.8.9, com o SHA-1 do
  asset index conferindo em todas; novo teste live ignorado
  `live_mojang_versions_e_plano` cobre o driver real de ponta a ponta.
- [x] **Legado pré-1.13 no `mojang.f`:** versões sem `arguments`
  (≤1.12.2) retornavam `game_args` vazio (o driver ignorava
  `minecraftArguments`) e não lançariam o jogo. O driver agora
  divide a string legada (pulando tokens vazios) em `game_args`;
  `jvm_args` segue vazio de propósito (o host adiciona `-cp`/flags).
  Confirmado ao vivo (1.12.2/1.8.9 com 18 game args) + teste mockado
  `legado_usa_minecraft_arguments`. Raízes já semeadas mantêm o
  `games/mojang.f` antigo até o arquivo ser apagado (seed nunca
  sobrescreve) — a correção do curl vai no exe e não depende disso.
- Natives nas versões atuais (≥1.19.3): conferido ao vivo que a
  Mojang divide natives em libraries separadas
  (`<coord>:natives-<os>`, com `rules`); o plano as inclui como
  artifacts no classpath e o LWJGL extrai — `com_natives=0` é o
  formato esperado, sem mudança.

## 9. Convenções de código

- Núcleo **sem** dependência de GUI.
- Nomes de código em **inglês**; comentários/docs em **português**; strings de
  UI/progresso **sempre** via chaves dos `languages/*.json` (nada hardcoded
  em pt-BR na GUI nem nas mensagens de progresso do núcleo).
- **O núcleo nunca conhece drivers pelo nome**: nenhuma ramificação por
  id de fonte/loader/runtime/jogo fora dos `.f`/testes. Dados de formato
  público (nomes de arquivo de metadados, coordenadas Maven) são specs,
  não drivers — ver §5.7.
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

1. **"Forge" como fonte:** Forge não é repositório de mods; a fonte
   embarcada é o `modrinth.f`. Adicionar outra fonte = escrever um novo
   `.f` de capacidade `source`. Loaders (Fabric/Quilt/Forge/NeoForge)
   são drivers de capacidade `loader` que devolvem planos; o núcleo
   executa a mecânica estável (merge, classpath, processors).
2. **JVM:** meta é **desempenho máximo** (resolvido). Padrão Temurin/HotSpot +
   flags de GC estilo Aikar's; OpenJ9/GraalVM como opção. Validar flags por
   versão de Java.
3. **Forge/NeoForge:** os `processors` exigem execução com a JVM gerenciada.
   O driver devolve o plano; o núcleo roda os processors (mecânica estável).
   Testar em várias versões.
4. **Legal/EULA:** baixar apenas arquivos oficiais; não redistribuir.
5. **Assets:** grande volume; prever retomada, cache e paralelismo moderado.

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
