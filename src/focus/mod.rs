//! `foundation focus`: 入口発話から作業モード（focus）を `foundation decide` の仕組みで選び、助言か「人間へ戻す」結果を返す（#208）。
//!
//! 候補は host が持つ4つ（inspect / implement / verify / answer）で、`foundation decide` は選ぶだけである。
//! 結果は助言であり、ツールの制御には使わない。
//! 判断できないときは人間へ戻す（fail closed）。入出力の形は `intake-hint` と同じである。

mod judge;

const QUESTIONS: &str = include_str!("questions.json");

pub fn run(args: &[String]) -> i32 {
    crate::intake_hint::run_with("focus", QUESTIONS, judge::judge, args)
}
