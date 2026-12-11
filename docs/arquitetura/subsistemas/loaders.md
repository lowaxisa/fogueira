# Loaders (drivers `loader` via Fogo)

Loaders são **drivers Fogo** (capacidade `loader`) que devolvem um **plano
declarativo**; o núcleo executa a mecânica estável. Contrato em
[`docs/FOGO/contratos/loader.md`](../../FOGO/contratos/loader.md) (dono único). Cada driver implementa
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
