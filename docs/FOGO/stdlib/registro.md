# Registro entre módulos — builtins diretos, sem capacidade
- `function_call(registro, função, args) -> valor` — chama
  uma função **exportada** (registro = `meta.id` do alvo), com
  retorno. `args` é um array (ou `nil`). A função chamada recebe
  sempre, antes dos seus argumentos, `call_filepath` (caminho do
  `.f` chamador) e `call_fileregister` (`meta.id` do chamador).
  Função não exportada/alvo inexistente é erro. É builtin como
  `len`/`push`: todo `.f` pode chamar, sem capacidade nenhuma.
- `function_export(["nome", ...])` — no topo do `.f`,
  declara quais funções **deste** arquivo vão ao registro. Também
  builtin de todos (qualquer pasta, `misc/` inclusa): nenhuma
  capacidade libera o registro, e chamar no topo nunca derruba
  o load por causa disso.
- Não existem namespaces `register` nem `core`. A capacidade `module` existe
  mas **não libera namespace**: é o marcador "lib fora do
  domínio" — `misc/` ganha `module` automaticamente no loader
  e a seleção de domínio do Rust filtra `c != "module"`
  (ver [`module.md`](../contratos/module.md)).
