use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq)]
pub struct Rule {
    pub action: Option<String>,
    pub enabled: Option<String>,
    pub event: Option<String>,
    pub name: Option<String>,
    pub pattern: Option<String>,
}

impl Rule {
    pub fn is_disabled(&self) -> bool {
        self.enabled
            .as_deref()
            .is_some_and(|v| v.eq_ignore_ascii_case("false"))
    }

    pub fn event(&self) -> Option<&str> {
        self.event.as_deref()
    }
}

pub struct RuleFile {
    pub file_name: Option<String>,
    pub text: String,
}

pub struct LoadedRule {
    pub body: String,
    pub file_name: Option<String>,
    pub rule: Rule,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GateguardRecord {
    #[serde(default)]
    pub hard_link: bool,
    pub key: String,
    #[serde(default)]
    pub sensitive: bool,
}
