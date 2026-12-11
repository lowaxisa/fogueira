# Integração no núcleo

Todas as capacidades são implementadas sobre o registro genérico
(`crates/core/src/drivers.rs`); a árvore de módulos é a de
[`docs/arquitetura/arvore-de-modulos.md`](../arquitetura/arvore-de-modulos.md)
(dono único).

- Adaptadores convertem `Value` ↔ tipos normalizados, chamam a função e
  validam o resultado; planos são traduzidos para structs Rust e executados
  pelo núcleo. O núcleo nunca ramifica por nome de driver.
- Erros de um driver não derrubam o app: viram erro daquela capacidade.
- Semeação, recriação forçada e precedência dos drivers no disco:
  [`docs/arquitetura/subsistemas/drivers-fogo.md`](../arquitetura/subsistemas/drivers-fogo.md) (dono único).
