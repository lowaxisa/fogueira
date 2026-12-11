# Release

Argumentos: [`argumentos.md`](argumentos.md). Saídas: [`saidas.md`](saidas.md).
Riscos residuais: [`riscos-conhecidos.md`](riscos-conhecidos.md).

`./build.ps1 -Release` força `-Target all` e:

1. Lê a versão de `[workspace.package]` no `Cargo.toml` (regex limitada à
   seção).
2. Exige a tag `v<versão>`.
3. Exige árvore limpa. `-AllowDirty` libera.
4. Se a tag não apontar para o `HEAD`, aborta; `-AllowDirty` rebaixa para
   aviso.
5. Compila Windows e Linux. Se qualquer alvo falhar, sai com código `1` e
   não mexe no pacote anterior.
6. Monta o pacote em staging:
   - binários Windows e Linux;
   - `LICENSES.md`, `LICENSE`, `OFL.txt` (obrigatórios);
   - `RELEASE_NOTES.md` (mensagem da tag + commits desde a tag anterior);
   - `SHA256SUMS.txt` com LF cobrindo **todos** os arquivos anteriores.
7. Só então apaga o `dist/release-v<versão>/` antigo e promove o staging.

A tag deve ser criada depois do commit final da release. Com
`-AllowDirty`, o pacote pode não corresponder à tag — use só para testar.
Não há assinatura de binário nem de tag; ver riscos conhecidos.
