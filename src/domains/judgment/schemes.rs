use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Provider {
    TypeSafe,
    Microsoft,
    OpenAi,
    OpenAiCodex,
}

pub struct Options {
    pub provider: Provider,
    pub spec: String,
    pub model: Option<String>,
    pub dry_run: bool,
    pub timeout: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum Input {
    Text(String),
    Json(Value),
    Scalar(Value),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Choice {
    pub description: String,
    pub value: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Level {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum QuestionKind {
    Predicate,
    Choice { choices: Vec<Choice> },
    Score { levels: Vec<Level> },
}

#[derive(Serialize, Deserialize)]
pub struct Question {
    pub instructions: String,
    pub name: String,
    #[serde(flatten)]
    pub kind: QuestionKind,
}

#[derive(Serialize, Deserialize)]
pub struct Spec {
    pub input: Input,
    pub questions: Vec<Question>,
}

#[derive(Serialize)]
pub struct DryRun<'a> {
    pub body: &'a RequestBody,
    pub method: &'static str,
    pub url: &'a str,
}

pub struct Target {
    pub url: String,
    pub auth_header: (&'static str, String),
    pub body: RequestBody,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum RequestBody {
    OpenAi(OpenAiRequest),
    TypeSafe(TypeSafeRequest),
}

#[derive(Serialize)]
pub struct OpenAiRequest {
    pub input: OpenAiInput,
    pub model: String,
    pub questions: Vec<OpenAiQuestion>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum OpenAiInput {
    Text(String),
    Messages(Vec<OpenAiMessage>),
}

#[derive(Serialize)]
pub struct OpenAiMessage {
    pub content: Vec<OpenAiInputJson>,
    pub role: &'static str,
}

#[derive(Serialize)]
pub struct OpenAiInputJson {
    pub data: Value,
    #[serde(rename = "type")]
    pub kind: &'static str,
}

#[derive(Serialize)]
pub struct OpenAiQuestion {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<Choice>>,
    pub instructions: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<OpenAiLevel>>,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
}

#[derive(Serialize)]
pub struct OpenAiLevel {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub label: String,
}

#[derive(Serialize)]
pub struct TypeSafeRequest {
    pub model: String,
    pub questions: BTreeMap<String, TypeSafeQuestion>,
    pub state: Value,
}

#[derive(Serialize)]
pub struct TypeSafeQuestion {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub criteria: Option<TypeSafeCriteria>,
    pub instructions: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum TypeSafeCriteria {
    Choice(BTreeMap<String, String>),
    Score(Vec<String>),
}

#[derive(Deserialize)]
pub struct RawAnswer {
    pub name: Option<String>,
    #[serde(flatten)]
    pub body: RawAnswerBody,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum RawAnswerBody {
    Predicate {
        probability: Option<Number>,
    },
    Choice {
        choice: Option<String>,
        probabilities: Option<Vec<ChoiceProbability>>,
    },
    Score {
        probabilities: Option<Vec<ScoreProbability>>,
    },
}

#[derive(Deserialize)]
pub struct ChoiceProbability {
    pub value: Option<String>,
    pub probability: Option<Number>,
}

#[derive(Deserialize)]
pub struct ScoreProbability {
    pub value: Option<u64>,
    pub label: Option<String>,
    pub probability: Option<Number>,
}

#[derive(Serialize)]
pub struct NormalizedResponse {
    pub answers: BTreeMap<String, NormalizedAnswer>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum NormalizedAnswer {
    Predicate {
        noul: Number,
    },
    Choice {
        choice: String,
        probabilities: BTreeMap<String, Number>,
    },
    Score {
        legend: BTreeMap<String, String>,
        probabilities: BTreeMap<String, Number>,
    },
}

#[derive(Deserialize)]
pub struct CodexAuth {
    pub tokens: Option<CodexTokens>,
}

#[derive(Deserialize)]
pub struct CodexTokens {
    pub access_token: Option<String>,
}

#[derive(Deserialize)]
pub struct ApprovalRequest {
    pub messages: Vec<ApprovalMessage>,
}

#[derive(Deserialize)]
pub struct ApprovalMessage {
    pub role: String,
    pub content: String,
}

#[derive(Serialize, Deserialize)]
pub struct ApprovalResponse {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<ApprovalChoice>,
}

#[derive(Serialize, Deserialize)]
pub struct ApprovalChoice {
    pub index: u8,
    pub message: ApprovalAssistantMessage,
    pub finish_reason: String,
}

#[derive(Serialize, Deserialize)]
pub struct ApprovalAssistantMessage {
    pub role: String,
    pub content: String,
}

pub fn approval_response(content: &str, created: u64) -> ApprovalResponse {
    ApprovalResponse {
        id: "approval-bridge".to_string(),
        object: "chat.completion".to_string(),
        created,
        model: "foundation-approval-bridge".to_string(),
        choices: vec![ApprovalChoice {
            index: 0,
            message: ApprovalAssistantMessage {
                role: "assistant".to_string(),
                content: content.to_string(),
            },
            finish_reason: "stop".to_string(),
        }],
    }
}
