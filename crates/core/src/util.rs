//! Utilidades genéricas compartilhadas (busca por trecho em listas de ids).

/// Busca por trecho: mantém todo id que **contém** o texto em qualquer
/// posição (sem distinção de caixa). Texto vazio mantém tudo; espaços nas
/// bordas são ignorados.
pub fn filter_version_ids<'a>(ids: &'a [String], query: &str) -> Vec<&'a str> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return ids.iter().map(String::as_str).collect();
    }
    ids.iter()
        .map(String::as_str)
        .filter(|id| id.to_lowercase().contains(&q))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtro_por_trecho() {
        let ids = vec![
            "26.4".to_string(),
            "1.21.4".to_string(),
            "1.20.1".to_string(),
            "24w01a".to_string(),
        ];
        assert_eq!(
            filter_version_ids(&ids, ""),
            ids.iter().map(String::as_str).collect::<Vec<_>>()
        );
        assert_eq!(
            filter_version_ids(&ids, "1"),
            vec!["1.21.4", "1.20.1", "24w01a"]
        );
        assert_eq!(filter_version_ids(&ids, "a"), vec!["24w01a"]);
        assert_eq!(filter_version_ids(&ids, "26"), vec!["26.4"]);
        assert_eq!(filter_version_ids(&ids, " 1.2 "), vec!["1.21.4", "1.20.1"]);
        assert!(filter_version_ids(&ids, "999").is_empty());
    }
}
