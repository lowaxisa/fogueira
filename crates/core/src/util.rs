//! Utilidades genéricas compartilhadas (busca por trecho, subprocessos).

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

/// Marca um comando filho para rodar **sem janela de console** no Windows
/// (`CREATE_NO_WINDOW`), evitando que o terminal pisque a cada subprocesso
/// (curl, processors, Java do jogo). Em outros SOs é no-op.
pub fn hide_console_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_by_substring() {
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
