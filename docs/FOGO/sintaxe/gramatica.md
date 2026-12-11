# Gramática (EBNF simplificada)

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
