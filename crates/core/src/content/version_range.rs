//! Faixas de versão estilo Maven (`[1.20,1.21)`, `>=1.20 <1.21`, `1.20.x`,
//! `~1.20`/`^1.20`, `*`) usadas por metadados públicos de mods.

fn parse_version(text: &str) -> Vec<u64> {
    text.split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|ch| ch.is_ascii_digit()).collect();
            digits.parse::<u64>().unwrap_or(0)
        })
        .collect()
}

/// Compara duas versões segmento a segmento (ausente = 0).
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let left = parse_version(a);
    let right = parse_version(b);
    let len = left.len().max(right.len());
    for i in 0..len {
        let x = left.get(i).copied().unwrap_or(0);
        let y = right.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            std::cmp::Ordering::Equal => continue,
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

fn satisfies_bracket(version: &str, range: &str) -> Option<bool> {
    let open = range.chars().next()?;
    let close = range.chars().last()?;
    if (open != '[' && open != '(') || (close != ']' && close != ')') {
        return None;
    }
    let inner = &range[1..range.len().saturating_sub(1)];
    // Valor único (`[1.20.1]`): fronteiras dos dois lados sobre o mesmo alvo.
    let (low, high) = match inner.split_once(',') {
        Some((low, high)) => (low.trim(), high.trim()),
        None => (inner.trim(), inner.trim()),
    };
    let above_low = if low.is_empty() {
        true
    } else {
        match compare_versions(version, low) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Equal => open == '[',
            std::cmp::Ordering::Less => false,
        }
    };
    let below_high = if high.is_empty() {
        true
    } else {
        match compare_versions(version, high) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Equal => close == ']',
            std::cmp::Ordering::Greater => false,
        }
    };
    Some(above_low && below_high)
}

fn satisfies_wildcard(version: &str, pattern: &str) -> Option<bool> {
    let lower = pattern.to_lowercase();
    if !lower.contains('x') && !lower.contains('*') {
        return None;
    }
    let wanted: Vec<&str> = pattern.split('.').collect();
    let have: Vec<&str> = version.split('.').collect();
    for (index, segment) in wanted.iter().enumerate() {
        if *segment == "x" || *segment == "*" || *segment == "X" {
            // Coringa casa este segmento, mas os seguintes ainda valem.
            continue;
        }
        if have.get(index).copied() != Some(segment) {
            return Some(false);
        }
    }
    Some(true)
}

fn satisfies_clause(version: &str, clause: &str) -> bool {
    let clause = clause.trim();
    if clause.is_empty() {
        return true;
    }
    let (op, target) = if let Some(rest) = clause.strip_prefix(">=") {
        (">=", rest)
    } else if let Some(rest) = clause.strip_prefix("<=") {
        ("<=", rest)
    } else if let Some(rest) = clause.strip_prefix("==") {
        ("==", rest)
    } else if let Some(rest) = clause.strip_prefix('>') {
        (">", rest)
    } else if let Some(rest) = clause.strip_prefix('<') {
        ("<", rest)
    } else if let Some(rest) = clause.strip_prefix('=') {
        ("=", rest)
    } else {
        ("==", clause)
    };
    let cmp = compare_versions(version, target.trim().trim_matches(|c| c == ' '));
    match op {
        ">=" => cmp != std::cmp::Ordering::Less,
        "<=" => cmp != std::cmp::Ordering::Greater,
        ">" => cmp == std::cmp::Ordering::Greater,
        "<" => cmp == std::cmp::Ordering::Less,
        _ => cmp == std::cmp::Ordering::Equal,
    }
}

/// Limite superior exclusivo de `~alvo`/`^alvo` (estilo npm):
/// `~1.20.1` → `<1.21.0`; `^1.20.1` → `<2.0.0` (com `0.x`, sobe o segmento
/// significativo em vez do major).
fn upper_bound(target: &str, caret: bool) -> String {
    let mut segments = parse_version(target);
    if segments.is_empty() {
        segments.push(0);
    }
    let bump_at = if caret {
        segments.iter().position(|value| *value != 0).unwrap_or(0)
    } else {
        segments.len().saturating_sub(2)
    };
    segments[bump_at] += 1;
    for value in &mut segments[bump_at + 1..] {
        *value = 0;
    }
    segments
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(".")
}

/// `version` satisfaz `range`?
pub fn satisfies(version: &str, range: &str) -> bool {
    let range = range.trim();
    if range.is_empty() || range == "*" {
        return true;
    }
    if let Some(result) = satisfies_bracket(version, range) {
        return result;
    }
    // `~1.20.1` / `^1.20.1`: da versão alvo até o limite superior exclusivo.
    if let Some(target) = range.strip_prefix('~').or_else(|| range.strip_prefix("^")) {
        let caret = range.starts_with('^');
        let target = target.trim().strip_prefix('=').unwrap_or(target).trim();
        return satisfies_clause(version, &format!(">={target}"))
            && satisfies_clause(version, &format!("<{}", upper_bound(target, caret)));
    }
    // Faixas por operadores separadas por espaço ou vírgula
    // (`>=1.20 <1.21`, `>=1.20,<1.21`).
    if range.contains(['<', '>', '=']) {
        return range
            .split([',', ' '])
            .filter(|part| !part.trim().is_empty())
            .all(|part| satisfies_clause(version, part));
    }
    if let Some(result) = satisfies_wildcard(version, range) {
        return result;
    }
    compare_versions(version, range) == std::cmp::Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faixas_maven() {
        assert!(satisfies("1.20.1", "[1.20,1.21)"));
        assert!(!satisfies("1.21", "[1.20,1.21)"));
        assert!(!satisfies("1.19.4", "[1.20,1.21)"));
        assert!(satisfies("1.20.1", ">=1.20 <1.21"));
        assert!(!satisfies("1.21.4", ">=1.20 <1.21"));
        assert!(satisfies("1.20.9", "1.20.x"));
        assert!(!satisfies("1.21.0", "1.20.x"));
        assert!(satisfies("1.20.9", "1.x.9"));
        assert!(!satisfies("1.20.10", "1.x.9"));
        assert!(satisfies("9.9.9", "*"));
        assert!(satisfies("1.20.1", ""));
        assert!(satisfies("0.16.0", "[0.16.0,0.17.0]"));
        assert!(!satisfies("0.17.1", "[0.16.0,0.17.0]"));
        assert!(satisfies("2.0", "(,2.0]"));
        // Valor único entre colchetes e faixas por vírgula.
        assert!(satisfies("1.20.1", "[1.20.1]"));
        assert!(!satisfies("1.20.2", "[1.20.1]"));
        assert!(satisfies("1.20.1", ">=1.20,<1.21"));
        assert!(!satisfies("1.21.0", ">=1.20,<1.21"));
        // `~` compatível e `^` caret.
        assert!(satisfies("1.20.9", "~1.20.1"));
        assert!(!satisfies("1.21.0", "~1.20.1"));
        assert!(satisfies("1.20.0", "~1.20"));
        assert!(!satisfies("1.19.9", "~1.20"));
        assert!(satisfies("1.21.4", "^1.20.1"));
        assert!(!satisfies("2.0.0", "^1.20.1"));
        assert!(satisfies("0.16.5", "^0.16.0"));
        assert!(!satisfies("0.17.0", "^0.16.0"));
    }
}
