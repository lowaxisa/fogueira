## 10. Regras para evoluir a linguagem

- **Drivers descrevem, não executam:** nada de FS/processos no `.f`; só HTTP/JSON
  e retorno de dados/planos.
- Manter **pequena**: qualquer coisa que possa ser feita com mapas/listas/funções
  não entra na linguagem.
- Compatibilidade: o contrato por capacidade (este documento) é a versão;
  sem campo de versão no `meta()`. Mudanças de sintaxe exigem atualizar
  todos os drivers embutidos e documentar.
- Nada de classes, metatabelas, herança ou threads na v1.
