pub fn parse_cpu_millicores(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() || s.starts_with('-') {
        return None;
    }
    let (number, divisor) = if let Some(n) = s.strip_suffix('n') {
        (n, 1_000_000.0_f64)
    } else if let Some(n) = s.strip_suffix('u') {
        (n, 1_000.0_f64)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 1.0_f64)
    } else {
        let cores: f64 = s.parse().ok()?;
        if !cores.is_finite() || cores < 0.0 {
            return None;
        }
        return Some((cores * 1000.0).round() as u64);
    };
    let value: f64 = number.trim().parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some((value / divisor).round() as u64)
}

pub fn parse_memory_mib(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() || s.starts_with('-') {
        return None;
    }
    const SUFFIXES: &[(&str, f64)] = &[
        ("Ki", 1024.0),
        ("Mi", 1024.0 * 1024.0),
        ("Gi", 1024.0 * 1024.0 * 1024.0),
        ("Ti", 1024.0 * 1024.0 * 1024.0 * 1024.0),
        ("Pi", 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0),
        ("Ei", 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0),
        ("K", 1_000.0),
        ("M", 1_000_000.0),
        ("G", 1_000_000_000.0),
        ("T", 1_000_000_000_000.0),
        ("P", 1_000_000_000_000_000.0),
        ("E", 1_000_000_000_000_000_000.0),
    ];
    let (number, bytes_per_unit) = SUFFIXES
        .iter()
        .find_map(|(suffix, mult)| s.strip_suffix(suffix).map(|n| (n, *mult)))
        .unwrap_or((s, 1.0));
    let value: f64 = number.trim().parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let mib = value * bytes_per_unit / (1024.0 * 1024.0);
    if !mib.is_finite() || mib < 0.0 {
        return None;
    }
    Some(mib.round() as u64)
}

pub fn fmt_cpu(millicores: u64) -> String {
    format!("{millicores}m")
}

pub fn fmt_mib(mib: u64) -> String {
    format!("{mib}Mi")
}

pub fn usage_percent(used: u64, limit: Option<u64>, request: Option<u64>) -> Option<u64> {
    let budget = limit.filter(|v| *v > 0).or(request.filter(|v| *v > 0))?;
    Some(used.saturating_mul(100) / budget)
}

pub fn budget_label(
    used: u64,
    limit: Option<u64>,
    request: Option<u64>,
    fmt: fn(u64) -> String,
) -> String {
    let used_s = fmt(used);
    if let Some(limit) = limit.filter(|v| *v > 0) {
        format!("{used_s} / {}", fmt(limit))
    } else if let Some(request) = request.filter(|v| *v > 0) {
        format!("{used_s} / {} req", fmt(request))
    } else {
        used_s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_millicores_suffixes() {
        assert_eq!(parse_cpu_millicores("100m"), Some(100));
        assert_eq!(parse_cpu_millicores("250m"), Some(250));
        assert_eq!(parse_cpu_millicores("1"), Some(1000));
        assert_eq!(parse_cpu_millicores("2"), Some(2000));
        assert_eq!(parse_cpu_millicores("1.5"), Some(1500));
        assert_eq!(parse_cpu_millicores("0.1"), Some(100));
        assert_eq!(parse_cpu_millicores("1000u"), Some(1));
        assert_eq!(parse_cpu_millicores("1500u"), Some(2));
        assert_eq!(parse_cpu_millicores("1000000n"), Some(1));
        assert_eq!(parse_cpu_millicores("1000000000n"), Some(1000));
    }

    #[test]
    fn cpu_rejects_garbage() {
        assert_eq!(parse_cpu_millicores(""), None);
        assert_eq!(parse_cpu_millicores("nope"), None);
        assert_eq!(parse_cpu_millicores("-1"), None);
        assert_eq!(parse_cpu_millicores("100Mi"), None);
    }

    #[test]
    fn memory_binary_and_decimal() {
        assert_eq!(parse_memory_mib("128Mi"), Some(128));
        assert_eq!(parse_memory_mib("1Gi"), Some(1024));
        assert_eq!(parse_memory_mib("1.5Gi"), Some(1536));
        assert_eq!(parse_memory_mib("0.5Gi"), Some(512));
        assert_eq!(parse_memory_mib("1024Ki"), Some(1));
        assert_eq!(parse_memory_mib("512Ki"), Some(1));
        assert_eq!(parse_memory_mib("1Ti"), Some(1024 * 1024));
        assert_eq!(parse_memory_mib("1048576"), Some(1));
        assert_eq!(parse_memory_mib("1M"), Some(1));
        assert_eq!(parse_memory_mib("1G"), Some(954));
    }

    #[test]
    fn memory_rejects_garbage() {
        assert_eq!(parse_memory_mib(""), None);
        assert_eq!(parse_memory_mib("-4Mi"), None);
        assert_eq!(parse_memory_mib("lots"), None);
    }

    #[test]
    fn percent_prefers_limit_then_request() {
        assert_eq!(usage_percent(245, Some(1000), Some(500)), Some(24));
        assert_eq!(usage_percent(50, None, Some(200)), Some(25));
        assert_eq!(usage_percent(50, Some(0), Some(200)), Some(25));
        assert_eq!(usage_percent(50, None, None), None);
        assert_eq!(
            budget_label(245, Some(1000), Some(100), fmt_cpu),
            "245m / 1000m"
        );
        assert_eq!(budget_label(10, None, Some(40), fmt_mib), "10Mi / 40Mi req");
    }
}
