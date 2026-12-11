## 8. Implementação (Rust)

Módulo `crates/core/src/fogo/` (**implementado**):

```
mod.rs        # FogoModule: carrega código, expõe call("search", ctx)
lexer.rs      # tokens + posição (linha/coluna)
ast.rs        # nós (Expr, Stmt)
parser.rs     # recursive descent por precedência (cadeia or/and/comparação/...)
value.rs      # Value, truthiness, igualdade, conversões, Rc<RefCell> p/ list/map
interp.rs     # avaliador tree-walking + escopos + limites
stdlib.rs     # builtins puros + namespaces por capacidade (register/http/archive) (liga ao host Rust)
fs_api.rs     # namespace fs escopado (root gravável / runtime read-only)
super_api.rs  # process.spawn/kill/wait + http.download (só root aceito)
error.rs      # FogoError com linha/coluna
```

- Sem bytecode por enquanto; interpretação direta sobre o AST.
- `Value::Function` carrega `Rc` do AST + ambiente de captura (closures).
- Limites do interpretador: passos máximos (5_000_000) e profundidade de
  chamada (200). Tempo/tamanho de rede pertencem ao transporte do host
  (timeouts do `CurlClient`/`ReqwestClient`), não ao sandbox da linguagem.
- Integração de rede: o builtin `http` usa um `HttpClient` injetado
  (`crates/core/src/http/`: `mod.rs` com o contrato + helpers,
  `curl.rs`, `reqwest.rs`). Transporte padrão = `curl` do sistema
  (`CurlClient`, sem build scripts); `reqwest` bloqueante atrás da feature
  `reqwest`. O interpretador é síncrono e roda em threads de job na GUI.

## 9. Integração no núcleo

Todas as capacidades são implementadas sobre o registro genérico
(`crates/core/src/drivers.rs`):

```
drivers.rs       # DriverRegistry: lê .f do disco, indexa por id/capacidade
sources/         # FogoSource -> trait ModSource (tipos normalizados)
loaders/mod.rs   # FogoLoader -> LoaderPlan (+ content_paths)
loaders/plan.rs  # executor de planos (libraries/files/processors)
java/            # FogoRuntime -> candidatos + flags; manager executa download/extração
minecraft/game.rs# FogoGame -> GamePlan
```

- Defaults shipped em `crates/core/assets/drivers/{find,load,root}/*.f`
  (`misc/` nasce vazia no boot, sem arquivo shipped),
  incorporados com `include_str!` **só na tabela de seed** do boot
  (`drivers.rs::ensure_default_drivers`); o runtime nunca os lê embutidos.
  A recriação forçada de Configurações usa a mesma tabela sobrescrevendo
  (`drivers.rs::force_default_drivers`).
- Usuário: `<root>/drivers/{find,load,root,misc}/*.f` (semeados no
  boot); mesmo `id` sobrescreve o default anterior — dá para
  corrigir/adicionar sem recompilar.
- Adaptadores convertem `Value` ↔ tipos normalizados, chamam a função e
  validam o resultado; planos são traduzidos para structs Rust e executados
  pelo núcleo. O núcleo nunca ramifica por nome de driver.
- Erros de um driver não derrubam o app: viram erro daquela capacidade.

