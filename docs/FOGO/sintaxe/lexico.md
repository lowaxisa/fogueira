# Léxico

- Comentários de linha: `//` até o fim da linha (somente `//`).
- Strings: `"..."` ou `'...'`, escapes `\n \t \r \" \' \\`. Escape
  desconhecido vira o próprio caractere escapado (ex.: `\x` = `x`); sem `\u`.
- Números: `123`, `3.14` (sem hex, sem expoente).
- Palavras-chave: `function if then elseif else end while do for in
  return break try except and or not nil true false`.
- Identificadores: começam com letra (Unicode) ou `_` e continuam com
  letras/números/`_` (ex.: `café`, `user_name2`).
