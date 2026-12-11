# Contratos de API dos drivers

`meta()` é obrigatória. Ela declara **quais capacidades** o driver implementa; o
host instala um adaptador Rust para cada uma e valida os retornos.

**Regra de ouro:** o driver **descreve**, o Rust **executa**. O `.f` só faz
HTTP/JSON e devolve dados ou um **plano**; nunca escreve em disco, extrai arquivos
nem roda processos. **Exceção:** a categoria `root` ([`root.md`](root.md)) recebe o
`fs` escopado à raiz de dados para manutenção (migrações etc.).

| Capacidade | Funções |
|------------|---------|
| `source`   | `search`, `project`, `versions` (obrig.); `hash_lookup` (opc.) |
| `loader`   | `loader_versions`, `loader_plan`; `content_paths` (obrig. no driver dono da instância) |
| `runtime`  | `runtime_versions`; `runtime_flags`, `java_exe`, `java_major` (opc.) |
| `game`     | `game_versions`, `game_plan` |
| `root`     | `start_on_boot(ctx)` (todo boot); `routine(ctx)` (periódico, `routine_sleep_time` do meta) |
| `network`  | (stdlib) namespaces `http`/`archive` — sem ela, rede nem é instalada |
| — (builtins) | registro entre módulos: `function_export`/`function_call` diretos, de todos e sem capacidade (`utils.f`, `routine.f`, `boot.f`) |
| `module`   | (marcador) nenhum namespace/função: lib fora do domínio — a seleção filtra `c != "module"`; `misc/` ganha no loader |
