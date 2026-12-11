# Drivers via **Fogo** (resumo - contrato mora em `docs/FOGO/`)

**Princípio:** o núcleo Rust gerencia o que **não muda** (estado, arquivos,
hashes, classpath, launch, UI); tudo que é **externo e mutável** vira um driver
`.f` que devolve **dados/planos declarativos**. O Rust não conhece endpoints nem
formatos específicos: carrega o driver, chama a função da capacidade e executa a
mecânica estável. **Contrato completo (assinaturas, `ctx`, tipos por
capacidade): [`docs/FOGO/contratos/`](../../FOGO/contratos/visao-geral.md) — dono
único; nada de contrato duplicado aqui.** Linguagem, stdlib e
implementação: [`docs/FOGO/visao-geral.md`](../../FOGO/visao-geral.md).

| Capacidade | Driver | O que o `.f` descreve | O Rust executa |
|------------|--------|-----------------------|----------------|
| `source`   | Modrinth (shipped `find/modrinth.f`) | busca/projeto/versões/arquivos | baixar/instalar conteúdo |
| `loader`   | vanilla (init, shipped `load/vanilla.f`), Fabric, Quilt, Forge, NeoForge (`load/`) | versões + plano (libs/files/processors/args) | merge de version JSON, download, processors, launch |
| `runtime`  | Temurin (`find/temurin.f` download + `load/generic_runner.f` lado load); GraalVM/OpenJ9 exigiriam driver novo | versões de JVM + URLs + flags padrão (`runtime_flags`) | baixar/extrair/selecionar `java`, aplicar flags |
| `game`     | manifesto Mojang (shipped `find/mojang.f`) | lista/JSON de versões | instalar/lançar |
| `root`     | serviços shipped `root/boot.f`, `root/routine.f` | `start_on_boot`/`routine` + super API | chamar no boot/timer, com `fs`/`process`/`http.download` gated |

Capacidades ortogonais (`network`, `module`), namespaces
resolvidos do `meta()` por união de capacidades e registro entre
módulos como builtins diretos sem capacidade: o contrato mora em
[`docs/FOGO/contratos/`](../../FOGO/contratos/visao-geral.md) e a regra de
estado no [`RULES.md`](../../../RULES.md) — aqui só o ponteiro.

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
  `boot.f` roda via `start_on_boot` em todo boot (depois da semeadura,
  antes da GUI carregar idioma/configurações); `routine.f` roda a cada
  `routine_sleep_time` do `meta()` no tick da GUI. Só é aceito como root
  quem está em `root/` **e** declara `root` nas `capabilities` — só ele
  recebe a super API (`fs`, `process`, `http.download`). Intervalo shipped/
  fallback, registro (builtins), `module` e migração em `.f`:
  [`docs/FOGO/contratos/root.md`](../../FOGO/contratos/root.md) e
  [`registro.md`](../../FOGO/contratos/registro.md) e
  [`RULES.md`](../../../RULES.md).

#### Costura e linguagem (ponteiros - sem duplicar contrato)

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
  [`docs/FOGO/implementacao.md`](../../FOGO/implementacao.md) — dono único;
  aqui só o ponteiro.
- **Proibido** ramificar no núcleo por nome de driver/fonte/loader: ids
  vêm dos dados (`meta()`/registro). Exceção consciente: nomes de
  *formatos públicos* em disco (`fabric.mod.json`, `mods.toml`,
  `pack.mcmeta`, `modrinth.index.json`, coordenadas Maven) — specs de
  arquivo, não lógica de driver.
