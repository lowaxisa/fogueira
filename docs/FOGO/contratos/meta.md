# meta()

```lua
return {
  id = "modrinth",                -- único, minúsculo
  name = "Modrinth",              -- exibição
  capabilities = ["source"],      -- domínio: source|loader|runtime|game|root; stdlib: network; marcador: module
  kinds = ["mod", "resourcepack", "shader", "modpack", "datapack"], -- só source
  mods = true,                     -- só loader/game: suporta mods (vanilla: false)
  default = true,                  -- loader/runtime-load padrão quando o host não escolhe
  routine_sleep_time = 30000,      -- só root: período de routine(ctx)
}
```

- `capabilities`: categorias implementadas. Por compatibilidade, os nomes
  granulares de source (`search`, `project`, `versions`, `hash_lookup`)
  também são aceitos e **implicam** `source`.
- `kinds`: só para `source`; subconjunto de `mod`, `resourcepack`, `shader`,
  `modpack`, `datapack`.
- Um driver pode ter mais de uma capacidade (ex.: uma fonte que também instala
  um loader).
- Capacidades de stdlib são ortogonais às de domínio e compõem por
  união (resolvidas do `meta()` sondado): `network` libera os
  namespaces `http`/`archive`, `root` (só em `root/`) libera
  `fs`/`process`/`http.download`/`path`, `runtime` libera a visão
  read-only de `java/` + `path` — no combo `root`+`runtime` vale
  o `fs` gravável da raiz de dados. Sem a capacidade, o namespace
  nem é instalado (builtins puros são de todos). O registro entre
  módulos não é capacidade: `function_export`/`function_call`
  são builtins diretos ([`registro.md`](registro.md)). Ver
  [`stdlib/visao-geral.md`](../stdlib/visao-geral.md).
- Pastas são organização: `find/` (baixa), `load/` (planeja),
  `root/` (serviços), `misc/` (código qualquer/lib). A seleção de
  domínio não olha a pasta: filtra pela capacidade **`module`**
  (`c != "module"`) — tudo em `misc/` ganha `module`
  automaticamente no loader (única exceção por pasta), e
  declará-la em qualquer pasta tira o driver do domínio (um
  loader com `module` não aparece como loader).

## Capacidades

`meta()` é obrigatória em todo driver e declara as `capabilities`; os
namespaces são resolvidos por presença a partir desse meta. O contrato
completo de cada capacidade (funções, `ctx`, tipos e pastas de driver) é o
dono em [`visao-geral.md`](visao-geral.md).

A stdlib cresce **sob demanda**: quando um driver precisar de uma função
nova (ex.: `archive.json_at`), ela entra no host e é documentada em
[`stdlib/visao-geral.md`](../stdlib/visao-geral.md) — não há fase separada de “estender a linguagem”.
