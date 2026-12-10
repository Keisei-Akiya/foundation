use serde::Serialize;

pub fn emit<T: Serialize>(reply: &T) {
    println!(
        "{}",
        serde_json::to_string(reply).unwrap_or_else(|_| "{}".to_owned())
    );
}
