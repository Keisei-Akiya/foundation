use std::process::{Command, Stdio};

/// 通知コマンドを標準入出力を閉じて実行し、結果は無視する。
pub fn spawn(program: &str, args: &[String]) {
    let _ = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
