# Launch vanilla

1. Garantir versão instalada + JVM + (loader, se houver).
2. **Classpath:** libs aplicáveis (paths Maven) + client jar. No Windows,
   separador `;` (else `:`).
3. **Natives:** extrair para `instances/<nome>/natives/` (o game dir é a
   própria pasta da instância) e passar `-Djava.library.path=...`.
4. **JVM args, nesta ordem:** `arguments.jvm` dos planos (resolver rules e
   placeholders) + flags do driver de runtime + `java_args` da instância +
   `-Djava.library.path`/`-cp`/`-Dminecraft.launcher.*` conforme venham nos
   version JSONs via drivers (`version`, `brand`).
5. **Game args:** `arguments.game` com o vocabulário de placeholders do
   contrato ([`docs/FOGO/contratos/game.md`](../../FOGO/contratos/game.md)). Resolução
   customizada fica desligada: as rules que pedem `--width`/`--height` não
   casam (sem feature).
6. **Spawn:** `std::process::Command` (+ threads para stdio), capturar
   stdout/stderr e emendar no console da UI (streaming). Registrar código
   de saída.
7. Suportar `--versionType` e conta offline corretamente (legacy).
