pub mod session_summary;

pub fn valid_id(v: &str, max: usize, extra: &str) -> bool {
    !v.is_empty()
        && v.len() <= max
        && v.split('/').all(|p| p != "." && p != "..")
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._".contains(c) || extra.contains(c))
}
