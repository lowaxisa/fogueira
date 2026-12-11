## 1. Valores

| Tipo       | Exemplos |
|------------|----------|
| `nil`      | `nil` |
| `boolean`  | `true`, `false` |
| `number`   | `42`, `3.14` (tudo `f64`) |
| `string`   | `"olá"`, `'ok'` |
| `list`     | `[1, 2, 3]` |
| `map`      | `{ id = "x", "User-Agent" = "..." }` |
| `function` | `function(a) return a end` (closures) |

**Listas e mapas são tipos distintos** (diferente de Lua). `[]` = lista vazia;
`{}` = mapa vazio. **Índices base 0.**

## 2. Léxico

- Comentários de linha: `//` até o fim da linha (somente `//`).
- Strings: `"..."` ou `'...'`, escapes `\n \t \r \" \' \\`. Escape
  desconhecido vira o próprio caractere escapado (ex.: `\x` = `x`); sem `\u`.
- Números: `123`, `3.14` (sem hex, sem expoente).
- Palavras-chave: `function if then elseif else end while do for in
  return break try except and or not nil true false`.
- Identificadores: começam com letra (Unicode) ou `_` e continuam com
  letras/números/`_` (ex.: `café`, `user_name2`).

## 3. Gramática (EBNF simplificada)

```ebnf
program        := statement*

statement      := funcDecl | ifStmt | whileStmt
                | forStmt | tryStmt | returnStmt | breakStmt | assignOrExpr

funcDecl       := "function" NAME "(" params ")" block "end"
ifStmt         := "if" expr "then" block
                  ( "elseif" expr "then" block )*
                  ( "else" block )? "end"
whileStmt      := "while" expr "do" block "end"
forStmt        := "for" NAME ("," NAME)? "in" expr "do" block "end"
tryStmt        := "try" block "except" NAME? block "end"
returnStmt     := "return" expr?
breakStmt      := "break"
assignOrExpr   := expr ( "=" expr )?          -- "=" só se expr for lvalue

block          := statement*

expr           := or
or             := and ( "or" and )*
and            := comparison ( "and" comparison )*
comparison     := concat ( ("==" | "!=" | "<" | "<=" | ">" | ">=") concat )*
concat         := additive ( ".." additive )*
additive       := mul ( ("+" | "-") mul )*
mul            := unary ( ("*" | "/" | "%") unary )*
unary          := ("not" | "-") unary | postfix
postfix        := primary ( "." NAME | "[" expr "]" | "(" args ")" )*
primary        := NUMBER | STRING | "nil" | "true" | "false"
                | NAME | "(" expr ")" | list | map | funcLit
list           := "[" ( expr ("," expr)* )? "]"
map            := "{" ( entry ("," entry)* )? "}"
entry          := ( NAME | STRING ) "=" expr
funcLit        := "function" "(" params ")" block "end"

params         := ( NAME ("," NAME)* )?
args           := ( expr ("," expr)* )?
```

Precedência (baixa → alta): `or`, `and`, `== != < <= > >=` (mesmo nível,
associativo à esquerda), `..`, `+ -`, `* / %`, unário `not -`, pós-fixos
(`.`, `[]`, chamada).

Sem `;` — quebras de linha não são significativas.

## 4. Semântica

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

