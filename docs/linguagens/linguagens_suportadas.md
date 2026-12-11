# Linguagens suportadas

Os textos de UI e de progresso do núcleo vivem em JSONs de idioma. Os
arquivos shipped ficam em `crates/base/assets/languages/` e são semeados em
`<raiz>/languages/` no primeiro boot (só onde faltarem). A contagem de
chaves muda com o tempo; o número atual fica em
[`docs/status/o-que-funciona.md`](../status/o-que-funciona.md).

| `meta.id` | Nome exibido | `meta.default` | Aliases | Arquivo |
|---|---|---|---|---|
| `english` | English | **sim** | `en`, `en-us` | `english.json` |
| `portuguese-brazil` | Português (Brasil) | não | `portuguese`, `pt`, `pt-br` | `portuguese-brazil.json` |
| `spanish` | Español | não | `es`, `espanol`, `español` | `spanish.json` |
| `german` | Deutsch | não | `de`, `deutsch` | `german.json` |
| `french` | Français | não | `fr`, `francais`, `français` | `french.json` |
| `russian` | Русский | não | `ru` | `russian.json` |
| `japanese` | 日本語 | não | `ja` | `japanese.json` |
| `chinese-simplified` | 简体中文 | não | `chinese`, `simplified-chinese`, `zh`, `zh-cn`, `zh-hans` | `chinese-simplified.json` |
| `arabic` | العربية | não | `ar` | `arabic.json` |

Como os arquivos são descobertos: [`descoberta_e_resolucao.md`](descoberta_e_resolucao.md).
Para acrescentar um idioma: [`adicionar_um_idioma.md`](adicionar_um_idioma.md).
Armadilhas: [`cuidado_com_elas.md`](cuidado_com_elas.md).
