# Onde o destino do conteúdo é decidido

Quem sabe **onde instalar** é o driver do **loader da instância**
(`content_paths`, capacidade `loader`). Contrato e campos: ver
[`loader.md`](../contratos/loader.md) §Conteúdo. A fonte só busca/baixa; o
núcleo pergunta ao loader da instância e não tem pasta padrão hardcoded.
