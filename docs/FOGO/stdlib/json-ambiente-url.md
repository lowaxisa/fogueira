# JSON / ambiente / URL
- `json.parse(s) -> value` (erro se inválido)
- `json.encode(v) -> string`, `json.encode_pretty(v) -> string`
- `env.get(name) -> string|nil` (só variáveis com prefixo `FOGUEIRA_`)
- `url.encode(s) -> string` (percent-encoding)
