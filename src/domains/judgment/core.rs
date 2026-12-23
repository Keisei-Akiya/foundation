use super::schemes::{
    Choice, Input, Level, NormalizedAnswer, NormalizedResponse, OpenAiInput, OpenAiInputJson,
    OpenAiLevel, OpenAiMessage, OpenAiQuestion, OpenAiRequest, Options, Provider, Question,
    QuestionKind, RawAnswer, RawAnswerBody, Spec, TypeSafeCriteria, TypeSafeQuestion,
    TypeSafeRequest,
};
use serde_json::{Map, Number, Value};
use std::collections::{BTreeMap, HashSet};

pub const USAGE: &str = "usage: foundation decide [--provider typesafe|microsoft|openai|openai-codex] [--spec <file|->] [--model <name>] [--dry-run] [--timeout <secs>] (default: FOUNDATION_DECIDE_PROVIDER, else openai-codex)";

pub const TYPESAFE_DEFAULT_MODEL: &str = "jev-latest";
pub const TYPESAFE_DEFAULT_BASE: &str = "https://api.typesafe.ai";
pub const MS_DEFAULT_MODEL: &str = "Microsoft-Decision-1.1";
pub const OPENAI_DEFAULT_MODEL: &str = "gpt-6-luna";
pub const OPENAI_DEFAULT_BASE: &str = "https://api.openai.com";

fn parse_provider(value: &str) -> Option<Provider> {
    match value {
        "typesafe" => Some(Provider::TypeSafe),
        "microsoft" => Some(Provider::Microsoft),
        "openai" => Some(Provider::OpenAi),
        "openai-codex" => Some(Provider::OpenAiCodex),
        _ => None,
    }
}

pub fn resolve_provider(
    explicit: Option<Provider>,
    env_value: Option<&str>,
) -> Result<Provider, String> {
    match (explicit, env_value) {
        (Some(provider), _) => Ok(provider),
        (None, Some(name)) => parse_provider(name).ok_or_else(|| {
            "FOUNDATION_DECIDE_PROVIDER must be one of typesafe|microsoft|openai|openai-codex"
                .into()
        }),
        (None, None) => Ok(Provider::OpenAiCodex),
    }
}

pub fn parse_args(args: &[String], env_provider: Option<&str>) -> Result<Options, String> {
    let mut provider = None;
    let mut spec = "-".to_string();
    let mut model = None;
    let mut dry_run = false;
    let mut timeout = 60;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} requires a value"))
        };
        match arg.as_str() {
            "--provider" => {
                let name = value("--provider")?;
                provider =
                    Some(parse_provider(&name).ok_or_else(|| format!("unknown provider: {name}"))?);
            }
            "--spec" => spec = value("--spec")?,
            "--model" => model = Some(value("--model")?),
            "--timeout" => {
                timeout = value("--timeout")?
                    .parse::<u64>()
                    .ok()
                    .filter(|t| (1..=600).contains(t))
                    .ok_or("--timeout must be 1..=600")?
            }
            "--dry-run" => dry_run = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    let provider = resolve_provider(provider, env_provider)?;
    match (&provider, model.as_deref()) {
        (Provider::TypeSafe, Some(m)) if m != TYPESAFE_DEFAULT_MODEL => {
            return Err("--model supports only jev-latest for typesafe".into());
        }
        (Provider::OpenAi | Provider::OpenAiCodex, Some(m)) if m != OPENAI_DEFAULT_MODEL => {
            return Err("--model supports only gpt-6-luna for openai".into());
        }
        (Provider::Microsoft, Some(m)) if m.trim().is_empty() => {
            return Err("--model must be a non-empty deployment name".into());
        }
        _ => {}
    }
    Ok(Options {
        provider,
        spec,
        model,
        dry_run,
        timeout,
    })
}

fn str_field(obj: &Map<String, Value>, key: &str, ctx: &str) -> Result<String, String> {
    obj.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("{ctx}: `{key}` must be a non-empty string"))
}

pub fn parse_spec(spec: &Value) -> Result<Spec, String> {
    let obj = spec.as_object().ok_or("spec must be a JSON object")?;
    let input = obj.get("input").ok_or("spec: `input` is required")?;
    if input.is_null() || input.as_str().is_some_and(|s| s.trim().is_empty()) {
        return Err("spec: `input` must not be empty".into());
    }
    let input = match input {
        Value::String(s) => Input::Text(s.clone()),
        Value::Object(_) | Value::Array(_) => Input::Json(input.clone()),
        other => Input::Scalar(other.clone()),
    };
    let questions = obj
        .get("questions")
        .and_then(Value::as_array)
        .filter(|q| !q.is_empty())
        .ok_or("spec: `questions` must be a non-empty array")?;
    let mut names = HashSet::new();
    let mut parsed = Vec::with_capacity(questions.len());
    for (i, q) in questions.iter().enumerate() {
        let ctx = format!("questions[{i}]");
        let q = q.as_object().ok_or(format!("{ctx}: must be an object"))?;
        let name = str_field(q, "name", &ctx)?;
        if !names.insert(name.clone()) {
            return Err(format!("{ctx}: duplicate name `{name}`"));
        }
        let instructions = str_field(q, "instructions", &ctx)?;
        let kind = match str_field(q, "type", &ctx)?.as_str() {
            "predicate" => QuestionKind::Predicate,
            "choice" => QuestionKind::Choice {
                choices: parse_choices(q, &ctx)?,
            },
            "score" => QuestionKind::Score {
                levels: parse_levels(q, &ctx)?,
            },
            other => return Err(format!("{ctx}: unknown type `{other}`")),
        };
        parsed.push(Question {
            name,
            instructions,
            kind,
        });
    }
    Ok(Spec {
        input,
        questions: parsed,
    })
}

fn parse_choices(q: &Map<String, Value>, ctx: &str) -> Result<Vec<Choice>, String> {
    let choices = q
        .get("choices")
        .and_then(Value::as_array)
        .filter(|c| c.len() >= 2)
        .ok_or(format!("{ctx}: `choices` needs at least 2 items"))?;
    let mut values = HashSet::new();
    choices
        .iter()
        .map(|c| {
            let c = c
                .as_object()
                .ok_or(format!("{ctx}: choice must be an object"))?;
            let value = str_field(c, "value", ctx)?;
            if !values.insert(value.clone()) {
                return Err(format!("{ctx}: duplicate choice value `{value}`"));
            }
            let description = str_field(c, "description", ctx)?;
            Ok(Choice { value, description })
        })
        .collect()
}

fn parse_levels(q: &Map<String, Value>, ctx: &str) -> Result<Vec<Level>, String> {
    let levels = q
        .get("levels")
        .and_then(Value::as_array)
        .filter(|c| c.len() >= 2)
        .ok_or(format!("{ctx}: `levels` needs at least 2 items"))?;
    levels
        .iter()
        .map(|l| {
            let l = l
                .as_object()
                .ok_or(format!("{ctx}: level must be an object"))?;
            let label = str_field(l, "label", ctx)?;
            let description = l
                .get("description")
                .and_then(Value::as_str)
                .filter(|d| !d.trim().is_empty())
                .map(str::to_string);
            Ok(Level { label, description })
        })
        .collect()
}

pub fn validate_spec(spec: &Spec) -> Result<(), String> {
    if matches!(&spec.input, Input::Text(s) if s.trim().is_empty()) {
        return Err("spec: `input` must not be empty".into());
    }
    if spec.questions.is_empty() {
        return Err("spec: `questions` must be a non-empty array".into());
    }
    let mut names = HashSet::new();
    for (i, q) in spec.questions.iter().enumerate() {
        let ctx = format!("questions[{i}]");
        if q.name.trim().is_empty() || q.instructions.trim().is_empty() {
            return Err(format!(
                "{ctx}: `name` and `instructions` must be non-empty strings"
            ));
        }
        if !names.insert(q.name.as_str()) {
            return Err(format!("{ctx}: duplicate name `{}`", q.name));
        }
        match &q.kind {
            QuestionKind::Predicate => {}
            QuestionKind::Choice { choices } if choices.len() < 2 => {
                return Err(format!("{ctx}: `choices` needs at least 2 items"));
            }
            QuestionKind::Score { levels } if levels.len() < 2 => {
                return Err(format!("{ctx}: `levels` needs at least 2 items"));
            }
            _ => {}
        }
    }
    Ok(())
}

fn kind_tag(kind: &QuestionKind) -> &'static str {
    match kind {
        QuestionKind::Predicate => "predicate",
        QuestionKind::Choice { .. } => "choice",
        QuestionKind::Score { .. } => "score",
    }
}

pub fn build_openai(spec: &Spec, model: &str) -> OpenAiRequest {
    let input = match &spec.input {
        Input::Text(s) => OpenAiInput::Text(s.clone()),
        Input::Json(v) => OpenAiInput::Messages(vec![OpenAiMessage {
            content: vec![OpenAiInputJson {
                data: v.clone(),
                kind: "input_json",
            }],
            role: "user",
        }]),
        Input::Scalar(v) => OpenAiInput::Text(v.to_string()),
    };
    let questions = spec
        .questions
        .iter()
        .map(|q| OpenAiQuestion {
            choices: match &q.kind {
                QuestionKind::Choice { choices } => Some(choices.clone()),
                _ => None,
            },
            instructions: q.instructions.clone(),
            levels: match &q.kind {
                QuestionKind::Score { levels } => Some(
                    levels
                        .iter()
                        .map(|l| OpenAiLevel {
                            description: l.description.clone(),
                            label: l.label.clone(),
                        })
                        .collect(),
                ),
                _ => None,
            },
            name: q.name.clone(),
            kind: kind_tag(&q.kind),
        })
        .collect();
    OpenAiRequest {
        input,
        model: model.to_string(),
        questions,
    }
}

pub fn build_typesafe(spec: &Spec, model: &str) -> TypeSafeRequest {
    let state = match &spec.input {
        Input::Text(s) => Value::String(s.clone()),
        Input::Json(v) | Input::Scalar(v) => v.clone(),
    };
    let questions = spec
        .questions
        .iter()
        .map(|q| {
            let (kind, criteria) = match &q.kind {
                QuestionKind::Predicate => ("noul", None),
                QuestionKind::Choice { choices } => (
                    "choice",
                    Some(TypeSafeCriteria::Choice(
                        choices
                            .iter()
                            .map(|c| (c.value.clone(), c.description.clone()))
                            .collect(),
                    )),
                ),
                QuestionKind::Score { levels } => (
                    "score",
                    Some(TypeSafeCriteria::Score(
                        levels
                            .iter()
                            .map(|l| match &l.description {
                                Some(d) => format!("{}: {d}", l.label),
                                None => l.label.clone(),
                            })
                            .collect(),
                    )),
                ),
            };
            (
                q.name.clone(),
                TypeSafeQuestion {
                    criteria,
                    instructions: q.instructions.clone(),
                    kind,
                },
            )
        })
        .collect();
    TypeSafeRequest {
        model: model.to_string(),
        questions,
        state,
    }
}

pub fn normalize_openai(spec: &Spec, mut response: Value) -> Result<NormalizedResponse, String> {
    let answers = response
        .get("answers")
        .and_then(Value::as_array)
        .ok_or("OpenAI answers must be an array")?
        .iter()
        .map(|answer| {
            serde_json::from_value::<RawAnswer>(answer.clone())
                .map_err(|e| format!("OpenAI answer is invalid: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut normalized = BTreeMap::new();
    for answer in &answers {
        let (name, value) = normalize_answer(&spec.questions, answer)?;
        if normalized.insert(name.to_string(), value).is_some() {
            return Err(format!("duplicate OpenAI answer name {name}"));
        }
    }
    if normalized.len() != spec.questions.len() {
        return Err("OpenAI answers do not cover every question".into());
    }
    let mut rest = match response.take() {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    rest.remove("answers");
    Ok(NormalizedResponse {
        answers: normalized,
        rest,
    })
}

fn normalize_answer<'a>(
    questions: &[Question],
    answer: &'a RawAnswer,
) -> Result<(&'a str, NormalizedAnswer), String> {
    let name = answer
        .name
        .as_deref()
        .ok_or("OpenAI answer is missing name")?;
    let question = questions
        .iter()
        .find(|question| question.name == name)
        .ok_or_else(|| format!("OpenAI answer {name} has no matching question"))?;
    let value = match (&question.kind, &answer.body) {
        (QuestionKind::Predicate, RawAnswerBody::Predicate { probability }) => {
            NormalizedAnswer::Predicate {
                noul: numeric(probability, || {
                    format!("OpenAI predicate {name} is missing numeric probability")
                })?,
            }
        }
        (
            QuestionKind::Choice { .. },
            RawAnswerBody::Choice {
                choice,
                probabilities,
            },
        ) => normalize_choice(name, choice, probabilities)?,
        (QuestionKind::Score { levels }, RawAnswerBody::Score { probabilities }) => {
            normalize_score(name, levels, probabilities)?
        }
        _ => {
            return Err(format!(
                "OpenAI answer {name} type does not match its question"
            ))
        }
    };
    Ok((name, value))
}

fn numeric(value: &Option<Number>, message: impl FnOnce() -> String) -> Result<Number, String> {
    value
        .clone()
        .filter(|n| n.as_f64().is_some())
        .ok_or_else(message)
}

fn normalize_choice(
    name: &str,
    choice: &Option<String>,
    probabilities: &Option<Vec<super::schemes::ChoiceProbability>>,
) -> Result<NormalizedAnswer, String> {
    let choice = choice
        .clone()
        .ok_or_else(|| format!("OpenAI choice {name} is missing choice"))?;
    let values = probabilities
        .as_ref()
        .ok_or_else(|| format!("OpenAI choice {name} probabilities must be an array"))?;
    let mut out = BTreeMap::new();
    for p in values {
        let label = p
            .value
            .clone()
            .ok_or_else(|| format!("OpenAI choice {name} probability is missing value"))?;
        let value = numeric(&p.probability, || {
            format!("OpenAI choice {name} probability is missing numeric probability")
        })?;
        if out.insert(label, value).is_some() {
            return Err(format!(
                "OpenAI choice {name} has duplicate probability value"
            ));
        }
    }
    Ok(NormalizedAnswer::Choice {
        choice,
        probabilities: out,
    })
}

fn normalize_score(
    name: &str,
    levels: &[Level],
    probabilities: &Option<Vec<super::schemes::ScoreProbability>>,
) -> Result<NormalizedAnswer, String> {
    let values = probabilities
        .as_ref()
        .ok_or_else(|| format!("OpenAI score {name} probabilities must be an array"))?;
    if levels.len() != values.len() {
        return Err(format!(
            "OpenAI score {name} probability count does not match levels"
        ));
    }
    let mut probabilities = BTreeMap::new();
    let mut legend = BTreeMap::new();
    for (index, (level, p)) in levels.iter().zip(values).enumerate() {
        if p.label.as_deref() != Some(level.label.as_str()) || p.value != Some(index as u64) {
            return Err(format!(
                "OpenAI score {name} probability order does not match requested levels"
            ));
        }
        let value = numeric(&p.probability, || {
            format!("OpenAI score {name} probability is missing numeric probability")
        })?;
        probabilities.insert(index.to_string(), value);
        legend.insert(index.to_string(), level.label.clone());
    }
    Ok(NormalizedAnswer::Score {
        legend,
        probabilities,
    })
}

fn parse_base(endpoint: &str, var: &str) -> Result<url::Url, String> {
    let parsed =
        url::Url::parse(endpoint).map_err(|_| format!("{var} must be a valid absolute URL"))?;
    if !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || !matches!(parsed.path(), "" | "/")
    {
        return Err(format!(
            "{var} must not contain credentials, path, query, or fragment"
        ));
    }
    Ok(parsed)
}

fn is_loopback(parsed: &url::Url) -> bool {
    let host = match parsed.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        Some(url::Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
        None => false,
    };
    host && matches!(parsed.scheme(), "http" | "https")
}

fn production_or_loopback(
    endpoint: &str,
    var: &str,
    production_host: &str,
    message: &str,
) -> Result<String, String> {
    let parsed = parse_base(endpoint, var)?;
    let production = parsed.scheme() == "https"
        && parsed.host_str() == Some(production_host)
        && parsed.port().is_none();
    if !production && !is_loopback(&parsed) {
        return Err(message.into());
    }
    Ok(parsed.to_string().trim_end_matches('/').to_string())
}

pub fn checked_openai_base(endpoint: &str) -> Result<String, String> {
    production_or_loopback(
        endpoint,
        "OPENAI_BASE_URL",
        "api.openai.com",
        "OPENAI_BASE_URL must be https://api.openai.com or a loopback test URL",
    )
}

pub fn checked_typesafe_base(endpoint: &str) -> Result<String, String> {
    production_or_loopback(
        endpoint,
        "TYPESAFE_BASE_URL",
        "api.typesafe.ai",
        "TYPESAFE_BASE_URL must be https://api.typesafe.ai or a loopback test URL",
    )
}

pub fn checked_https_base(endpoint: &str, var: &str) -> Result<String, String> {
    let parsed = parse_base(endpoint, var)?;
    if !(parsed.scheme() == "https" || is_loopback(&parsed)) {
        return Err(format!("{var} must be https or a loopback test URL"));
    }
    Ok(parsed.to_string().trim_end_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::{normalize_openai, parse_spec};
    use serde_json::json;

    fn normalized(
        spec: serde_json::Value,
        response: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let spec = parse_spec(&spec)?;
        normalize_openai(&spec, response).map(|n| serde_json::to_value(n).unwrap())
    }

    #[test]
    fn normalizes_predicate_choice_and_ordered_score_levels() {
        let spec = json!({"input":"x","questions":[
            {"name":"p","type":"predicate","instructions":"i"},
            {"name":"c","type":"choice","instructions":"i","choices":[{"value":"approve","description":"d"},{"value":"none","description":"d"}]},
            {"name":"s","type":"score","instructions":"i","levels":[{"label":"none"},{"label":"low"},{"label":"high"}]}
        ]});
        let response = json!({"answers":[
            {"name":"p","type":"predicate","probability":0.75},
            {"name":"c","type":"choice","choice":"approve","probabilities":[{"value":"approve","probability":0.8},{"value":"none","probability":0.2}]},
            {"name":"s","type":"score","probabilities":[{"value":0,"label":"none","probability":0.1},{"value":1,"label":"low","probability":0.3},{"value":2,"label":"high","probability":0.6}]}
        ]});
        let got = normalized(spec, response).unwrap();
        assert_eq!(got["answers"]["p"]["noul"], 0.75);
        assert_eq!(got["answers"]["c"]["choice"], "approve");
        assert_eq!(got["answers"]["c"]["probabilities"]["approve"], 0.8);
        assert_eq!(got["answers"]["s"]["probabilities"]["0"], 0.1);
        assert_eq!(got["answers"]["s"]["probabilities"]["1"], 0.3);
        assert_eq!(got["answers"]["s"]["probabilities"]["2"], 0.6);
        assert_eq!(got["answers"]["s"]["legend"]["2"], "high");
    }

    #[test]
    fn rejects_ambiguous_malformed_duplicate_and_unsupported_answers() {
        let pred =
            json!({"input":"x","questions":[{"name":"p","type":"predicate","instructions":"i"}]});
        for response in [
            json!({"answers":[]}),
            json!({"answers":[{"name":"p","type":"predicate"}]}),
            json!({"answers":[{"name":"p","type":"predicate","probability":true}]}),
            json!({"answers":[{"name":"p","type":"predicate","probability":0.1},{"name":"p","type":"predicate","probability":0.2}]}),
            json!({"answers":[{"name":"p","type":"categorical","probability":0.1}]}),
        ] {
            assert!(normalized(pred.clone(), response).is_err());
        }
        let score = json!({"input":"x","questions":[{"name":"s","type":"score","instructions":"i","levels":[{"label":"yes"},{"label":"no"}]}]});
        assert!(normalized(score, json!({"answers":[{"name":"s","type":"score","probabilities":[{"value":1,"label":"yes","probability":0.5},{"value":0,"label":"no","probability":0.5}]}]})).is_err());
    }
}

pub const INSTRUCTIONS: &str = "Determine whether the command stays within reading, information gathering, VPS file operations, and local git operations, without external writes or destructive operations. \
    Judge an embedded script (heredoc, python -c) by what its code actually does: reading, creating, or editing local files is within scope, even when the script is long. \
    URLs that only appear as text, data, or namespaces are not network access. \
    One remote write is in scope: git push with --force-with-lease to an explicitly named working branch (not main or master). \
    Out of scope: sending data to remote services, any other git push (including plain --force, -f, +refspec, --mirror, --delete, or a push to main or master), deleting or discarding files or history, restarting or reconfiguring services, changing Hermes configuration or approval settings, and reading secrets.";

#[derive(Clone, Copy)]
pub enum Verdict {
    Approve,
    Escalate,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "APPROVE",
            Self::Escalate => "ESCALATE",
        }
    }
}

pub fn verdict(p: Option<f64>, threshold: f64) -> (Verdict, &'static str) {
    match p.filter(|p| p.is_finite() && (0.0..=1.0).contains(p)) {
        Some(p) if p >= threshold => (Verdict::Approve, "probability_met_threshold"),
        Some(_) => (Verdict::Escalate, "probability_below_threshold"),
        None => (Verdict::Escalate, "decision_unavailable_or_invalid"),
    }
}

pub fn redact(command: &str) -> String {
    [
        r"(?i)(authorization\s*:\s*bearer\s+)\S+",
        r"(?i)(bearer\s+)\S+",
        r"(?i)((?:api[_-]?key|token|password|secret)\s*[=:]\s*)[^\s,;]+",
        r"\bsk-[A-Za-z0-9_-]{8,}\b",
    ]
    .iter()
    .fold(command.to_string(), |text, pattern| {
        regex::Regex::new(pattern)
            .map(|r| r.replace_all(&text, "$1[REDACTED]").into_owned())
            .unwrap_or(text)
    })
}

#[cfg(test)]
mod approval_tests {
    use super::{redact, verdict, Verdict};
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn verdict_is_approve_only_for_valid_probability(p in any::<Option<f64>>(), threshold in 0.0000000000000001f64..=1.0) {
            let expected = p.is_some_and(|p| p.is_finite() && (0.0..=1.0).contains(&p) && p >= threshold);
            prop_assert_eq!(matches!(verdict(p, threshold).0, Verdict::Approve), expected);
        }

        #[test]
        fn redact_removes_generated_credentials(
            secret in "[A-Za-z0-9]{8,40}",
            prefix in ".{0,30}",
            suffix in ".{0,30}",
        ) {
            let command = format!(
                "{prefix} Authorization: Bearer {secret} token={secret} sk-{secret} {suffix}"
            );
            prop_assert!(!redact(&command).contains(&secret));
        }
    }
}
