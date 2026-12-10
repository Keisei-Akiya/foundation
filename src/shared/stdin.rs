use serde_json::Value;
use std::io::{self, Read};

pub const MAX_STDIN: usize = 1_048_576;

/// 標準入力を JSON として読む。上限超過や不正な JSON は `None`。
pub fn input() -> Option<Value> {
    let mut raw = String::new();
    if io::stdin()
        .take((MAX_STDIN + 1) as u64)
        .read_to_string(&mut raw)
        .is_err()
        || raw.len() > MAX_STDIN
    {
        return None;
    }
    serde_json::from_str(&raw).ok()
}
