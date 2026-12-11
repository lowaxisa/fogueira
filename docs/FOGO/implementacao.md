## 8. Implementação (Rust)

Crate `crates/fogo/` (pacote `fogueira-fogo`, **implementado**):

```
lib.rs        # FogoModule: carrega código, expõe call("search", ctx)
lexer.rs      # tokens + posição (linha/coluna)
ast.rs        # nós (Expr, Stmt)
parser/       # recursive descent por precedência: mod (cursor), guards (tetos), stmt, expr
value.rs      # Value, truthiness, igualdade, conversões, Rc<RefCell> p/ list/map
interp/       # avaliador tree-walking: mod (exec/eval + escopos), call, index
stdlib/       # builtins puros + registro (builtins diretos) + namespaces por capacidade: mod (helpers/path), pure, register, network, json (liga ao host Rust)
fs_api.rs     # namespace fs escopado (root gravável / runtime read-only)
super_api.rs  # process.spawn/kill/wait + http.download (só root aceito)
error.rs      # FogoError com linha/coluna
```

- Sem bytecode por enquanto; interpretação direta sobre o AST.
- `Value::Function` carrega `Rc` do AST + ambiente de captura (closures).
- Limites do interpretador: passos máximos (5_000_000) e profundidade de
  chamada (200). Tempo/tamanho de rede pertencem ao transporte do host
  (timeouts do `CurlClient`/`ReqwestClient`), não ao sandbox da linguagem.
- Guardas de profundidade (erro tipado localizado, arquivo pulado com
  log — nunca panic nem crescimento ilimitado): profundidade de parse
  `MAX_PARSE_DEPTH = 640` (`parser/guards.rs`), altura da AST produzida
  `MAX_AST_HEIGHT = 100` (`parser/guards.rs`) e profundidade de serialização
  JSON `MAX_JSON_DEPTH = 256` (`stdlib/json.rs`, cobre dado construído em
  runtime com ciclo, ex.: `a = []; push(a, a)`).
- Integração de rede: o builtin `http` usa um `HttpClient` injetado
  (`crates/base/src/http/`: `mod.rs` com o contrato + helpers,
  `curl.rs`, `reqwest.rs`). Transporte padrão = `curl` do sistema
  (`CurlClient`, sem build scripts); `reqwest` bloqueante atrás da feature
  `reqwest`. O interpretador é síncrono e roda em threads de job na GUI.

## 9. Integração no núcleo

Todas as capacidades são implementadas sobre o registro genérico
(`crates/core/src/drivers.rs`):

```
drivers.rs       # DriverRegistry: lê .f do disco, indexa por id/capacidade
drivers/seed.rs  # tabela de seed do boot + ensure/force_default_drivers
drivers/routines.rs # rotinas root (start_on_boot/routine) pelo mecanismo genérico
sources/         # FogoSource -> trait ModSource (tipos normalizados)
loaders/mod.rs   # FogoLoader -> LoaderPlan (+ content_paths)
loaders/plan.rs  # executor de planos (libraries/files/processors)
java/            # FogoRuntime -> candidatos + flags; manager executa download/extração
minecraft/game.rs# FogoGame -> GamePlan
```

- Defaults shipped em `crates/core/assets/drivers/{find,load,root}/*.f`
  (`misc/` nasce vazia no boot, sem arquivo shipped),
  incorporados com `include_str!` **só na tabela de seed** do boot
  (`drivers/seed.rs::ensure_default_drivers`, reexportado em `drivers.rs`); o runtime nunca os lê embutidos.
  A recriação forçada de Configurações usa a mesma tabela sobrescrevendo
  (`drivers/seed.rs::force_default_drivers`).
- Usuário: `<root>/drivers/{find,load,root,misc}/*.f` (semeados no
  boot); mesmo `id` sobrescreve o default anterior — dá para
  corrigir/adicionar sem recompilar.
- Adaptadores convertem `Value` ↔ tipos normalizados, chamam a função e
  validam o resultado; planos são traduzidos para structs Rust e executados
  pelo núcleo. O núcleo nunca ramifica por nome de driver.
- Erros de um driver não derrubam o app: viram erro daquela capacidade.

