use serde::{Deserialize, Serialize};

use crate::shared::schemes::lenient;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryRecord {
    #[serde(default, deserialize_with = "lenient")]
    pub event: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub session_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "lenient", skip_serializing)]
    pub context: Option<String>,
}

impl SummaryRecord {
    pub fn new(event: &str, session_id: &str, summary: Option<String>) -> Self {
        Self {
            event: Some(event.to_owned()),
            session_id: Some(session_id.to_owned()),
            summary,
            context: None,
        }
    }

    pub fn is_event(&self, event: &str) -> bool {
        self.event.as_deref() == Some(event)
    }
}

#[derive(Serialize)]
pub struct EvaluationRecord<'a> {
    pub event: &'static str,
    pub minimum_messages: usize,
    pub session_id: &'a str,
    pub status: &'static str,
    pub user_message_count: usize,
}

#[derive(Serialize, Deserialize)]
pub struct CountRecord {
    #[serde(default, deserialize_with = "lenient")]
    pub session_id: Option<String>,
}

#[derive(Serialize)]
pub struct MarkerRecord<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<bool>,
    pub event: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interrupted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'a str>,
    pub session_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_exit_reason: Option<&'a str>,
}

#[derive(Deserialize)]
pub struct MarkerEntry {
    #[serde(default, deserialize_with = "lenient")]
    pub event: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub interrupted: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub session_id: Option<String>,
}

#[derive(Serialize)]
pub struct SkillRun<'a> {
    pub outcome: &'static str,
    pub skill_id: &'a str,
    pub skill_version: &'a str,
    pub task_description: String,
}
