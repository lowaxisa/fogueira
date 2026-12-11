# Cuidados com as linguagens

Lista de idiomas e descoberta: [`linguagens_suportadas.md`](linguagens_suportadas.md).
Regras de estado: [`RULES.md`](../../RULES.md) §"Idiomas humanos são dados".

- **Nunca ramifique por idioma no Rust.** Nada de `if language == ...`,
  nomes de arquivo ou conteúdo traduzido em lógica. Só o `meta` do JSON
  (`id`/`name`/`default`/`aliases`) pode ser consultado.
- **Nenhum texto hardcoded.** Toda string de UI ou progresso é uma
  variante de `languages::Text`, com chave em `text_key.rs` e conversão
  inversa em `text_from.rs`.
- **Paridade é obrigatória.** Todos os JSONs shipped têm o mesmo conjunto
  de chaves, coberto por teste. Chave nova entra nos nove arquivos na
  mesma tarefa.
- **Preserve placeholders.** Uma tradução não pode remover nem renomear
  `{nome}` esperados pelo chamador.
- **Seed não sobrescreve.** O boot escreve só onde faltar. A opção
  "Forçar reescrita das linguagens padrão" reescreve apenas os arquivos
  shipped e mantém os extras do usuário.
- **Um único `meta.default`.** Mantenha ids e aliases únicos; colisões
  tornam a resolução dependente da ordem de descoberta.
- **UTF-8 sem BOM** no JSON.
- **Fontes embutidas cobrem os idiomas shipped.** O texto dinâmico
  (Modrinth, console, nomes) passa por `ui::safe_text` antes de
  renderizar; os ranges espelham os subsets das Noto embutidas. Se um
  idioma novo trouxer outro alfabeto, atualize os subsets, o
  `crates/gui/assets/fonts/OFL.txt` e o `safe_text` juntos.
- **Nunca dependa da fonte do sistema** para árabe/CJK/cirílico: o
  fallback estourava a cache de glifos do cosmic-text.
- **Não traduza** a marca `Fogueira`, nomes de usuário, caminhos ou ids de
  driver.
