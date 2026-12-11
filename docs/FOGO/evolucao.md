# Regras para evoluir a linguagem

- **Drivers descrevem, não executam:** nada de FS/processos/rede no `.f`
  fora dos namespaces da capacidade declarada (`root` em `root/` →
  super API; `network` → `http`/`archive`), resolvidos do `meta()`
  por união quando um `.f` tem várias capacidades. O registro entre
  módulos é builtin direto de todos (`function_export`/`function_call`),
  sem capacidade.
- Manter **pequena**: qualquer coisa que possa ser feita com mapas/listas/funções
  não entra na linguagem.
- Compatibilidade: o contrato por capacidade
  ([`contratos/visao-geral.md`](contratos/visao-geral.md)) é a versão; sem campo de versão no
  `meta()`. Mudanças de sintaxe exigem atualizar
  todos os drivers embutidos e documentar.
- Nada de classes, metatabelas, herança ou threads na v1.
- **Toda evolução é documentada na mesma tarefa** (`RULES.md` →
  "Documentação: tudo documentado, sempre"): sintaxe em `sintaxe/`,
  stdlib em `stdlib/`, contrato em `contratos/`, status em
  `docs/status/` e registro em `docs/SESSIONS/`.
