//! Hook ペイロードと、複数ドメインが共有する入出力の型。
//!
//! Hermes は型の揺れたペイロードも送り得るため、各フィールドは寛容に読む。
//! 型が合わないフィールドは「無い」ものとして扱い、フックは失敗しない。
use serde::de::{DeserializeOwned, Deserializer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 型が合わない値を `None` に落とす読み取り用ラッパ。
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Lenient<T>(pub Option<T>);

impl<'de, T: DeserializeOwned> Deserialize<'de> for Lenient<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(d)?;
        Ok(Self(serde_json::from_value(value).ok()))
    }
}

pub fn lenient<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    Ok(Option::<Lenient<T>>::deserialize(d)?.and_then(|l| l.0))
}

/// `null` と空文字以外なら真。エラー欄の有無判定に使う。
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let value = Value::deserialize(d)?;
    Ok(!value.is_null() && value != "")
}

/// 編集系ツールの `edits` / `operations` の一要素。
#[derive(Debug, Default, Deserialize)]
pub struct EditItem {
    #[serde(default, deserialize_with = "lenient")]
    pub path: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub file_path: Option<String>,
    #[serde(default, rename = "filePath", deserialize_with = "lenient")]
    pub file_path_camel: Option<String>,
}

/// `tool_input` または `args`。ツール共通で参照される項目だけを持つ。
#[derive(Debug, Default, Deserialize)]
pub struct ToolInput {
    #[serde(default, deserialize_with = "lenient")]
    pub command: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub workdir: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub path: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub file_path: Option<String>,
    #[serde(default, rename = "filePath", deserialize_with = "lenient")]
    pub file_path_camel: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub target: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub target_file: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub filename: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub notebook_path: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub old_string: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub new_string: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub content: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub edits: Option<Vec<Lenient<EditItem>>>,
    #[serde(default, deserialize_with = "lenient")]
    pub operations: Option<Vec<Lenient<EditItem>>>,
    #[serde(default, deserialize_with = "lenient")]
    pub skill_id: Option<String>,
    #[serde(default, rename = "skillId", deserialize_with = "lenient")]
    pub skill_id_camel: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub skill: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub skill_version: Option<String>,
    #[serde(default, rename = "skillVersion", deserialize_with = "lenient")]
    pub skill_version_camel: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub version: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Todo {
    #[serde(default, deserialize_with = "lenient")]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub content: Option<String>,
}

/// `conversation_history` の一要素。
#[derive(Debug, Default, Deserialize)]
pub struct Message {
    #[serde(default, deserialize_with = "lenient")]
    pub role: Option<String>,
    #[serde(default, rename = "type", deserialize_with = "lenient")]
    pub kind: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub content: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub tool_name: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub todos: Option<Vec<Lenient<Todo>>>,
    #[serde(default, deserialize_with = "lenient")]
    pub todo_list: Option<Vec<Lenient<Todo>>>,
}

/// API 利用量。プロバイダごとに名前が違うため全て別項目で受ける。
#[derive(Debug, Default, Deserialize)]
pub struct Usage {
    #[serde(default, deserialize_with = "lenient")]
    pub prompt_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub completion_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub output_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub cached_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub cache_read_input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub cache_creation_input_tokens: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ToolResult {
    #[serde(default, rename = "error", deserialize_with = "present")]
    pub failed: bool,
}

/// 実行プロファイル名。文字列以外が入っていても「別プロファイル」と区別できるようにする。
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Profile {
    Name(String),
    Other(serde::de::IgnoredAny),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestId {
    Text(String),
    Number(serde_json::Number),
}

/// Hermes フックが標準入力で受け取るペイロード全体。
#[derive(Debug, Default, Deserialize)]
pub struct HookPayload {
    #[serde(default, deserialize_with = "lenient")]
    pub hook_event_name: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub event: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub tool_name: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub session_id: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub cwd: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub final_response: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub user_message: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub prompt: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub status: Option<String>,
    #[serde(default, rename = "error_type", deserialize_with = "present")]
    pub error_type_present: bool,
    #[serde(default, rename = "error_message", deserialize_with = "present")]
    pub error_message_present: bool,
    #[serde(default, deserialize_with = "lenient")]
    pub result: Option<ToolResult>,
    #[serde(default, deserialize_with = "lenient")]
    pub is_first_turn: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub turn_index: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub tool_input: Option<ToolInput>,
    #[serde(default, deserialize_with = "lenient")]
    pub args: Option<ToolInput>,
    #[serde(default, deserialize_with = "lenient")]
    pub changed_paths: Option<Vec<Lenient<String>>>,
    #[serde(default, deserialize_with = "lenient")]
    pub conversation_history: Option<Vec<Lenient<Message>>>,
    #[serde(default, deserialize_with = "lenient")]
    pub usage: Option<Usage>,
    #[serde(default, deserialize_with = "lenient")]
    pub api_request_id: Option<RequestId>,
    #[serde(default, deserialize_with = "lenient")]
    pub response_model: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub model: Option<String>,
    #[serde(default)]
    pub profile: Option<Profile>,
    #[serde(default, deserialize_with = "lenient")]
    pub platform: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub reason: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub completed: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub interrupted: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    pub turn_exit_reason: Option<String>,
    /// ペイロードがオブジェクトでないときの JSON 型名（Python 表記）。
    #[serde(skip)]
    pub non_object: Option<&'static str>,
    /// `tool_input` の生 JSON。型付けできない任意内容を走査する用途専用。
    #[serde(skip)]
    pub tool_input_json: String,
}

impl HookPayload {
    pub fn parse(value: &Value) -> Self {
        let mut payload = Self::deserialize(value).unwrap_or_default();
        payload.non_object = (!value.is_object()).then(|| json_type(value));
        payload.tool_input_json =
            serde_json::to_string(value.get("tool_input").unwrap_or(&Value::Null))
                .unwrap_or_default();
        payload
    }

    /// `tool_input` を優先し、無ければ `args`。
    pub fn input(&self) -> Option<&ToolInput> {
        self.tool_input.as_ref().or(self.args.as_ref())
    }

    pub fn event_name(&self) -> &str {
        self.hook_event_name.as_deref().unwrap_or("")
    }

    /// `hook_event_name`、無ければ `event`。
    pub fn event_name_or_event(&self) -> &str {
        self.hook_event_name
            .as_deref()
            .or(self.event.as_deref())
            .unwrap_or("")
    }

    pub fn session(&self) -> &str {
        self.session_id.as_deref().unwrap_or("")
    }

    pub fn history(&self) -> Option<Vec<&Message>> {
        self.conversation_history
            .as_ref()
            .map(|items| items.iter().filter_map(|m| m.0.as_ref()).collect())
    }
}

fn json_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// 状態ファイル `pending-context` の一行。
#[derive(Debug, Serialize, Deserialize)]
pub struct PendingContext {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub session_id: String,
}

/// 状態ファイル `pending-context-cursor` の一行。
#[derive(Debug, Serialize, Deserialize)]
pub struct ContextCursor {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub session_id: String,
}

/// Hermes へ返す応答。キー順は従来出力（辞書順）に合わせてある。
#[derive(Serialize)]
pub struct ActionReply {
    pub action: &'static str,
    pub message: String,
}

#[derive(Serialize)]
pub struct DecisionReply {
    pub decision: &'static str,
    pub reason: String,
}

#[derive(Serialize)]
pub struct ContextReply {
    pub context: String,
}

#[derive(Serialize)]
pub struct ModifyReply {
    pub action: &'static str,
    pub args: ModifyArgs,
}

#[derive(Serialize)]
pub struct ModifyArgs {
    pub command: String,
}

pub fn block(message: impl Into<String>) -> ActionReply {
    ActionReply {
        action: "block",
        message: message.into(),
    }
}

pub fn proceed(message: impl Into<String>) -> ActionReply {
    ActionReply {
        action: "continue",
        message: message.into(),
    }
}
