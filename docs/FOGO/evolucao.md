## 10. Regras para evoluir a linguagem

- **Drivers descrevem, não executam:** nada de FS/processos/rede no `.f`
  fora dos namespaces da capacidade declarada (`root` em `root/` →
  super API; `network` → `http`/`archive`; `register` →
  `register.function_export`/`function_call` entre módulos).
- Manter **pequena**: qualquer coisa que possa ser feita com mapas/listas/funções
  não entra na linguagem.
- Compatibilidade: o contrato por capacidade (este documento) é a versão;
  sem campo de versão no `meta()`. Mudanças de sintaxe exigem atualizar
  todos os drivers embutidos e documentar.
- Nada de classes, metatabelas, herança ou threads na v1.
- **Toda evolução é documentada na mesma tarefa** (`RULES.md` →
  "Documentação: tudo documentado, sempre"): sintaxe em `sintaxe.md`,
  stdlib em `stdlib.md`, contrato em `contratos.md`, status em
  `docs/PLAN.md` e registro em `docs/SESSIONS/`.
