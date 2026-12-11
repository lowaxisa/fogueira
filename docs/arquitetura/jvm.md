# JVM: prioridade em desempenho

O objetivo é **o maior desempenho possível**, não o menor consumo/download.
Decisão: **abstrair um provedor de JVM** (para permitir escolha/experimentos),
com padrão voltado a performance:

- **Eclipse Temurin (HotSpot/OpenJDK):** padrão recomendado — JIT maduro,
  melhor *throughput* e compatibilidade ampla.
- **GraalVM CE (HotSpot):** opcional para JIT otimizado; exigiria um
  driver de runtime novo, validado por versão de MC.
- **OpenJ9 (Semeru):** possível para quem prioriza RAM, mas o throughput
  menor o deixa fora do padrão; também exigiria driver novo.
- **jlink:** é sobre **tamanho**, não desempenho; fora do escopo por ora.

Além da distribuição, o desempenho depende das flags da JVM. Quem declara
a política (estilo **Aikar's flags**, em função da memória alocada) é o
**driver de runtime** (`runtime_flags`); contrato em
[`runtime.md`](../FOGO/contratos/runtime.md). O usuário pode adicionar
argumentos próprios por instância (`java_args`), aplicados depois:

- GC padrão: **G1GC** com `MaxGCPauseMillis`, `G1NewSizePercent`, etc.
- `-Xms` = `-Xmx` (evita resize), ajustado à RAM da máquina.
- Aplicar apenas em Java ≥ 8/17 conforme aplicável; validar por versão.

A versão principal de Java **não** é fixa: usa-se `javaVersion.majorVersion`
do JSON de versão do Minecraft (fonte de verdade). Mapa aproximado:

| Versões do MC      | Java |
|--------------------|------|
| ≤ 1.16.5           | 8    |
| 1.17.x             | 16   |
| 1.18 – 1.20.4      | 17   |
| 1.20.5 – 1.21.x    | 21   |
| versões futuras    | ler do manifesto |

Provedores/endpoints sugeridos:

- Adoptium: `https://api.adoptium.net/v3/assets/latest/{feature}/{impl}?...`
  (`impl` = `hotspot` ou `openj9`).
- Azul Zulu: `https://api.azul.com/metadata/v1/zulu/packages/?java_version=...`.
