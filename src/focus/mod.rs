mod judge;

const QUESTIONS: &str = include_str!("questions.json");

pub fn run(args: &[String]) -> i32 {
    crate::intake_hint::run_with("focus", QUESTIONS, judge::judge, args)
}
