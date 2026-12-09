## 8. Implementação (Rust)

Módulo `crates/core/src/fogo/` (**implementado**):

```
mod.rs        # FogoModule: carrega código, expõe call("search", ctx)
lexer.rs      # tokens + posição (linha/coluna)
ast.rs        # nós (Expr, Stmt)
parser.rs     # recursive descent + Pratt para expressões
value.rs      # Value, truthiness, igualdade, conversões, Rc<RefCell> p/ list/map
interp.rs     # avaliador tree-walking + escopos + limites
stdlib.rs     # http/json/env/str/log/... (liga ao host Rust)
error.rs      # FogoError com linha/coluna
```

- Sem bytecode por enquanto; interpretação direta sobre o AST.
- `Value::Function` carrega `Rc` do AST + ambiente de captura (closures).
- Limites: passos máximos, profundidade de chamada, tamanho de string/lista e
  corpo de resposta HTTP; timeout opcional.
- Integração de rede: o builtin `http` usa um `HttpClient` injetado
  (`crates/core/src/http.rs`). Transporte padrão = `curl` do sistema
  (`CurlClient`, sem build scripts); `reqwest` bloqueante atrás da feature
  `reqwest`. O interpretador é síncrono; rodar em thread de job quando integrado
  à UI/async.

## 9. Integração no núcleo

Todas as capacidades são implementadas sobre o registro genérico
(`crates/core/src/drivers.rs`):

```
drivers.rs       # DriverRegistry: lê .f do disco, indexa por id/capacidade
sources/         # FogoSource -> trait ModSource (tipos normalizados)
loaders/mod.rs   # FogoLoader -> LoaderPlan (+ content_paths, loader_dep_id)
loaders/plan.rs  # executor de planos (libraries/files/processors)
java/            # FogoRuntime -> candidatos; manager executa download/extração
minecraft/game.rs# FogoGame -> GamePlan (+ pack_format_max)
```

- Defaults shipped em `crates/core/assets/{sources,loaders,runtimes,games}/*.f`,
  incorporados com `include_str!` **só na tabela de seed** do boot
  (`drivers.rs::ensure_default_drivers`); o runtime nunca os lê embutidos.
- Usuário: `<root>/{sources,loaders,runtimes,games}/*.f` (semeados no boot);
  mesmo `id` sobrescreve o default anterior — dá para corrigir/adicionar sem
  recompilar.
- Adaptadores convertem `Value` ↔ tipos normalizados, chamam a função e
  validam o resultado; planos são traduzidos para structs Rust e executados
  pelo núcleo. O núcleo nunca ramifica por nome de driver.
- Erros de um driver não derrubam o app: viram erro daquela capacidade.

