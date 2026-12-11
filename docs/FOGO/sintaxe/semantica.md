# Semântica

- **Escopo:** `x = expr` atualiza a variável existente mais próxima; se não
  existir, cria no **escopo atual** (bloco/função). Não há palavra-chave de
  declaração — atribuição é a declaração.
- **Atribuição:** `nome = v`, `obj.campo = v`, `lista[i] = v`.
- **Truthiness:** apenas `nil` e `false` são falsos; todo o resto é verdadeiro.
- **`and` / `or`:** curtos-circuitos estilo Lua, **retornam operandos**
  (`a or b` = `a` se truthy, senão `b`).
- **`..`:** concatenação; coage `number`/`bool`/`nil` para string. Lista/mapa
  em `..` gera erro.
- **`==` / `!=`:** por valor para nil/bool/number/string; listas e mapas
  comparam por **referência**.
- **Comparações** de tipos incompatíveis: `<` etc. geram erro; `==` = `false`.
- **`for a, b in x`:**
  - `x` lista → `a` = índice, `b` = valor.
  - `x` mapa → `a` = chave, `b` = valor.
  - `for v in lista do` → `v` = valor (com um só nome).
- **`break` / `return`** propagam até o bloco de função/loop.
- **`try ... except [nome] ... end`:** erro de execução no corpo (divisão
  por zero, índice fora, `error("...")`, erro de stdlib) pula para o
  tratador; `nome` (opcional) recebe a mensagem formatada do erro
  (`"erro de execução na linha L, coluna C: ..."`). `return`/`break` no
  corpo **não** são capturados; erro **dentro** do tratador propaga (try
  aninhado captura o do tratador interno no externo).
- **Funções** são valores de primeira classe e closures.
