# Decisões técnicas

| Área        | Escolha                          | Motivo |
|-------------|----------------------------------|--------|
| Linguagem   | Rust 2024                        | Segurança, performance, binário único. |
| GUI         | `iced` 0.14                      | Declarativa, puro Rust, tema escuro, sem webview. |
| Async       | `std::thread` + `mpsc`           | Jobs/downloads na GUI e no núcleo; o Fogo é `Rc` (não-`Send`). |
| HTTP        | `curl` do sistema; `reqwest` opcional | Sem build scripts por padrão; TLS do SO. |
| JSON        | `serde`/`serde_json`             | Manifestos e configs. |
| Drivers     | **Fogo** (`.f`, ver `docs/FOGO/visao-geral.md`) | Todo o que varia (fontes, loaders, runtimes) é descrito em linguagem própria; o Rust executa o que não muda. |
| Arquivos    | `zip`, `tar`, `flate2`           | Jars, modpacks `.mrpack`, JVM `.zip`. |
| Hash        | `sha1`, `sha2`                   | Verificação de downloads (Mojang usa SHA-1). |
| Erros       | tipados manuais no core (`Display`/`Error` via `languages::Text`, sem `thiserror`) | Erros localizados do domínio. |
| Logs        | log próprio (`logging.rs`)       | Sessão + espelho contínuo, line-buffered. |
| Datas dirs  | `directories`                    | `ProjectDirs` por SO + `FOGUEIRA_HOME`. |

Decisões resolvidas (antigas questões abertas): a fonte embarcada de
conteúdo é o driver `source` (`modrinth.f` — Forge não é repositório de
mods); loaders são drivers de capacidade `loader` que devolvem planos e o
núcleo executa a mecânica estável ([§5.4](subsistemas/loaders.md)); legal/EULA = baixar apenas
arquivos oficiais, nunca redistribuir ([§1, objetivo 4](visao.md)); assets têm volume
grande — cache e paralelismo moderado no executor ([§5.2](subsistemas/versoes-e-instalacao.md)).
