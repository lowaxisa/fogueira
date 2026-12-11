# Adicionar um idioma

Lista de idiomas: [`linguagens_suportadas.md`](linguagens_suportadas.md).
Cuidados obrigatórios: [`cuidado_com_elas.md`](cuidado_com_elas.md).

1. Copie um JSON existente e traduza os valores mantendo as chaves.
2. Preencha `meta` com `id`, `name`, `aliases` e `default: false` (só um
   idioma shipped pode ser `default`).
3. Salve em `languages/` (no disco do usuário) ou em
   `crates/base/assets/languages/` se for shipped.
4. Nenhum código Rust precisa mudar; se for shipped, acrescente também o
   seed e o teste de paridade.
