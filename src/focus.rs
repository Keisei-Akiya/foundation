//! `foundation focus`: pre_llm_call hook for automatic focus determination and advice injection.
//! Uses existing decide provider/model. Default disabled (opt-in via hook registration).
//! Input: only current user_message + previous_ai_message (no full history).
//! Abstain on route:human or communication failure. No conversation content is logged or saved.

use serde_json::{json, Value};

use crate::decide;

pub fn run(payload: &Value) {
    let user_message = payload
        .get("user_message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();

    if user_message.is_empty() {
        return;
    }

    let previous_ai_message = payload
        .get("previous_ai_message")
        .and_then(Value::as_str)
        .map(|s| s.to_string());

    // Build minimal spec for focus determination (Choice type per decision-model-knowledge)
    let spec = json!({
        "questions": [{
            "id": "focus_category",
            "type": "choice",
            "instructions": "Determine the focus category of the current user utterance given the previous AI message. Choose exactly one from: general, task, research, creative, human. Choose 'human' (route to human) if the utterance is not suitable for agent handling or should be routed away from the agent.",
            "state": {
                "user_message": user_message,
                "previous_ai_message": previous_ai_message
            }
        }]
    });

    // 10s timeout as specified; fail-open on error/timeout (no injection)
    match decide::communicate(&spec, 10) {
        Ok((result, _usage)) => {
            if let Ok(v) = serde_json::from_str::<Value>(&result) {
                // Normalized decide response has "answers"
                if let Some(answers) = v.get("answers") {
                    if let Some(choice) = answers
                        .get("focus_category")
                        .and_then(|a| a.get("value"))
                        .and_then(Value::as_str)
                    {
                        if choice == "human" {
                            return; // explicit abstain
                        }
                        let advice = format!(
                            "この発話の focus は {} です。エージェントはこれを考慮して応答してください。",
                            choice
                        );
                        let output = json!({ "context": advice });
                        println!("{}", serde_json::to_string(&output).unwrap());
                    }
                }
            }
            // Unparsable or no clear choice -> abstain (no output)
        }
        Err(_) => {
            // Communication failure or timeout -> no injection (fail-open)
        }
    }
}
