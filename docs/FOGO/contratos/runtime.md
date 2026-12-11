# Capacidade `runtime` (JVM)

```lua
function runtime_versions(ctx) -> [runtime] end  -- obrigatória
function runtime_flags(ctx) -> [string] end      -- opcional
```

- `ctx`: `os: string` (`windows`/`linux`/`macos`), `arch: string`,
  `major: number`.
- Retorno:
  `[ { id, version, os, arch, url, sha256?, size?, archive = "zip"|"tar.gz" } ]`.
- O host baixa, verifica, extrai e escolhe o `java` resultante. O driver não
  executa nada.
- `runtime_flags(ctx)` (opcional): `ctx` = `{ major }`; devolve a
  **política de flags literal** da JVM daquele provedor (heap/GC inclusos),
  ex.: `["-Xms2G", "-Xmx2G", "-XX:+UseG1GC", ...]`. Nenhum argumento Java —
  nem os de memória — mora no núcleo: sem a função, nenhuma flag extra é
  adicionada. Os argumentos editados por instância vêm depois dessas flags.
- `java_exe(ctx)` (lado *load* do detector): `ctx` = `{ major, os, arch,
  java_dir, candidates }`; devolve o **caminho** do executável ou `nil`.
  O driver `runtime` enxerga `java/` read-only (`fs`) e sonda
  `path.exists` nos candidatos — olha e devolve caminho, não executa nada.
- `java_major(ctx)`: `ctx` = `{ output }` (saída completa de
  `java -version`); devolve o **major** numérico ou `nil` (ex.: `"1.8.0_392"`
  → 8 no esquema legado, `"17.0.9"` → 17). Sem a função, nenhum candidato
  de sistema é aceito (a detecção é só um atalho antes do download).
- **Shipped:** `temurin.f` (`find/`, download — candidatos via Adoptium)
  e `generic_runner.f` (`load/`, par de qualquer runtime pelo `id` ou
  `default = true`: `runtime_flags` + `java_exe` + `java_major`).
