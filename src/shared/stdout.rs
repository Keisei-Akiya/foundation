use serde::Serialize;

/// 応答を 1 行の JSON として標準出力へ書く。
pub fn emit<T: Serialize>(reply: &T) {
    println!(
        "{}",
        serde_json::to_string(reply).unwrap_or_else(|_| "{}".to_owned())
    );
}
