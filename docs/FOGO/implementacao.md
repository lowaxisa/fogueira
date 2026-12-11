# Implementação (Rust)

A crate é `crates/fogo/` (pacote `fogueira-fogo`); a árvore de arquivos é a
de [`docs/arquitetura/arvore-de-modulos.md`](../arquitetura/arvore-de-modulos.md) (dono único).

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

A integração com o núcleo (registro, seed, adaptadores) é outro tema:
[`integracao-no-nucleo.md`](integracao-no-nucleo.md).

