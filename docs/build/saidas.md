# Saídas do build

Pipeline: [`pipeline.md`](pipeline.md). Release: [`release.md`](release.md).

- `dist/fogueira-windows-x86_64.exe`
- `dist/fogueira-linux-x86_64`
- `dist/SHA256SUMS.txt` (LF, cobre todos os `fogueira-*` presentes)
- `dist/release-v<versão>/` com o pacote da release
- `crates/gui/icon.ico` (gerado, gitignored)
- `LICENSES.md` (regenerado quando muda)

`dist/` é ignorado pelo Git. O upload da release no GitHub é manual.
Artefatos de execução que morem em `dist/fogueira/` não fazem parte do pacote
de release.
