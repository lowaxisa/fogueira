# Registro entre módulos (builtins diretos)

Usar o registro não é poder de `root` nem capacidade nenhuma:
`function_export` e `function_call` são **builtins diretos**,
de todos (como `len`/`push`), em qualquer pasta (`find/`,
`load/`, `root/` e `misc/` inclusa) — nenhuma sondagem de
`meta()` liga/desliga o registro, e chamar no topo nunca derruba
o load por causa disso:

```lua
-- no topo do .f: exporta só estas (chamáveis pelo meta.id deste arquivo)
function_export(["ping"])

function ping(call_filepath, call_fileregister)
  return "pong"
end
```

```lua
-- em qualquer módulo:
r = function_call("example-routine", "ping", [])
```

- `function_export(["nome", ...])`: declara quais funções **deste**
  arquivo vão ao registro. A publicação acontece no load, com as
  funções confirmadas no módulo.
- `function_call(registro, função, args)`: `registro` é o
  `meta.id` do alvo; `args` é um array (ou `nil`); **devolve** o
  retorno da função. Função não exportada (fora da lista ou alvo
  inexistente) é erro.
- A função exportada recebe **sempre** `call_filepath` e
  `call_fileregister` (caminho do `.f` e `meta.id` de **quem chamou**)
  antes dos seus argumentos declarados.
- Um módulo pode chamar outro, a si mesmo e rotinas (recursão
  limitada por `max_depth` do interpretador).
- Não existem namespaces `register` nem `core`.
