# Armadilhas conhecidas (aprendidas em produção)

- **Sem `local`:** atribuição declara no escopo atual (`x = ...`);
  `local` nem é palavra-chave. A linguagem é mistura Lua/Python:
  `if`/`elseif`/`else` com fechamentos `end` estilo Lua.
- **Não existe `~=`** (desigualdade Lua): use `!=`. O lexer rejeita `~`.
- **Índices de lista são base 0**: `parts[0]` é o primeiro; índice fora do
  alcance é erro em runtime (`índice N fora dos limites (len=M)`).
- **`type(x)`** devolve `"string"`, `"number"`, `"boolean"`, `"list"`,
  `"map"`, `"function"` ou `"nil"`.
- **BOM UTF-8** no início do arquivo é tolerado (editors do Windows às vezes
  gravam BOM); mesmo assim prefira gravar `.f` sem BOM.
- **Iterar mapas:** use `keys(mapa)` + acesso `mapa[chave]` (a ordem não é
  garantida).
- **Zip/binários:** corpos de `http.request` são texto — para ler JSON dentro
  de zip use `archive.json_at(url, entrada)` (baixa os bytes no host).
- **Loops grandes:** o interpretador tem limites de passos/recursão; faça o
  trabalho pesado (download/hash/extração) no host, via plano.
