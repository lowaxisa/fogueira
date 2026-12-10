//! Faixas de versão estilo Maven (`[1.20,1.21)`, `>=1.20 <1.21`, `1.20.x`, `*`).

fn parse_version(text: &str) -> Vec<u64> {
    text.split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|ch| ch.is_ascii_digit()).collect();
            digits.parse::<u64>().unwrap_or(0)
        })
        .collect()
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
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
    let (low, high) = inner.split_once(',')?;
    let low = low.trim();
    let high = high.trim();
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

/// `version` satisfaz `range`?
pub fn satisfies(version: &str, range: &str) -> bool {
    let range = range.trim();
    if range.is_empty() || range == "*" {
        return true;
    }
    if let Some(result) = satisfies_bracket(version, range) {
        return result;
    }
    if range.contains(' ') || range.contains(['<', '>', '=']) {
        for part in range.split_whitespace() {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let (op, target) = if let Some(rest) = part.strip_prefix(">=") {
                (">=", rest)
            } else if let Some(rest) = part.strip_prefix("<=") {
                ("<=", rest)
            } else if let Some(rest) = part.strip_prefix('>') {
                (">", rest)
            } else if let Some(rest) = part.strip_prefix('<') {
                ("<", rest)
            } else if let Some(rest) = part.strip_prefix("==") {
                ("==", rest)
            } else if let Some(rest) = part.strip_prefix('=') {
                ("=", rest)
            } else {
                ("==", part)
            };
            let cmp = compare_versions(version, target.trim());
            let ok = match op {
                ">=" => cmp != std::cmp::Ordering::Less,
                "<=" => cmp != std::cmp::Ordering::Greater,
                ">" => cmp == std::cmp::Ordering::Greater,
                "<" => cmp == std::cmp::Ordering::Less,
                _ => cmp == std::cmp::Ordering::Equal,
            };
            if !ok {
                return false;
            }
        }
        return true;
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
    }
}
