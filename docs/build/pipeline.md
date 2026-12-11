# Pipeline do build

Pré-requisitos: [`pre-requisitos.md`](pre-requisitos.md). Argumentos:
[`argumentos.md`](argumentos.md).

1. **Ícone:** porta `fire_icon(size)`/`fire_color` de
   `crates/gui/src/main.rs` para PowerShell, gera um PNG 256×256 dentro de
   `crates/gui/icon.ico` (só reescreve se o hash mudou). O `build.rs` da GUI
   embute o `.ico` no exe Windows via `winresource`. Com `-SkipIcon`, o
   arquivo existente é usado; o build Windows falha se ele não existir.
2. **Licenças:** regenera `LICENSES.md` a partir de
   `cargo metadata --locked` (sempre, antes de compilar). Falha se alguma
   dependência resolvida não declarar licença ou se algum `.ttf` embutido
   não estiver coberto pelo `OFL.txt`. Só reescreve o arquivo se o texto
   mudou.
3. **Windows:**
   `cargo build --release --locked --target x86_64-pc-windows-msvc -p fogueira`.
4. **Linux:**
   `cargo zigbuild --release --locked --target x86_64-unknown-linux-gnu.2.17 -p fogueira`.
5. **Artefatos:** copia os binários para `dist/` e grava
   `dist/SHA256SUMS.txt` com LF sobre todos os `fogueira-*` presentes.
6. **Release (`-Release`):** empacota em staging e substitui
   `dist/release-v<versão>/` só no fim, com sucesso. Processo em
   [`release.md`](release.md).

Cada alvo pedido roda em sequência; a falha de um é registrada, o outro
continua e o script termina com exit code `1`. O resumo lista sucessos e
falhas.
