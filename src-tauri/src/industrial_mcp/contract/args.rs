//! Arguments of the tools, read strictly.

use super::*;

// ---------------------------------------------------------------------------
// Arguments
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssetArgs {
    pub asset_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DescribeArgs {
    pub asset_id: String,
    pub tag_ids: Option<Vec<String>>,
    pub after_tag_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadArgs {
    pub asset_id: String,
    pub tag_ids: Vec<String>,
    pub max_age_ms: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CheckArgs {
    pub asset_id: String,
    pub project: ProjectSpec,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TestArgs {
    pub asset_id: String,
    pub project: ProjectSpec,
    pub scenario: Scenario,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubmitArgs {
    pub asset_id: String,
    pub title: String,
    pub summary: String,
    pub project: ProjectSpec,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TiaStatusArgs {
    pub asset_id: String,
    /// Look into this TIA Portal as well.
    pub process_id: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TiaTargetArgs {
    pub asset_id: String,
    pub target: CpuRef,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TiaRequestArgs {
    pub asset_id: String,
    pub direction: Direction,
    pub target: CpuRef,
    pub title: String,
    pub summary: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TiaResultArgs {
    pub asset_id: String,
    pub transfer_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProposalArgs {
    pub asset_id: String,
    pub proposal_id: String,
}

/// Like `parse`, but says what is wrong: a client that writes a project has to be
/// able to mend it. The text repeats names of fields and values of the client, and
/// goes to that client only.
pub fn parse_project<T: serde::de::DeserializeOwned>(
    arguments: Option<JsonObject>,
) -> Result<T, String> {
    serde_json::from_value(Value::Object(arguments.unwrap_or_default()))
        .map_err(|e| clean_text(&e.to_string(), 300))
}

pub fn parse<T: serde::de::DeserializeOwned>(
    arguments: Option<JsonObject>,
) -> Result<T, CallError> {
    serde_json::from_value(Value::Object(arguments.unwrap_or_default()))
        .map_err(|_| CallError::InvalidArgument("arguments do not match the input schema"))
}

pub fn check_tag_ids(ids: &[String]) -> Result<(), CallError> {
    if ids.is_empty() || ids.len() > MAX_TAGS {
        return Err(CallError::InvalidArgument("tagIds must hold 1 to 100 ids"));
    }
    if !ids.iter().all(|id| is_tag_id(id)) {
        return Err(CallError::InvalidArgument(
            "a tag id must have 1 to 80 characters and no control characters",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    if !ids.iter().all(|id| seen.insert(id)) {
        return Err(CallError::InvalidArgument("tagIds must not repeat"));
    }
    Ok(())
}

pub fn max_age(requested: Option<u64>) -> Result<Duration, CallError> {
    match requested.unwrap_or(DEFAULT_MAX_AGE_MS) {
        ms if ms <= LARGEST_MAX_AGE_MS => Ok(Duration::from_millis(ms)),
        _ => Err(CallError::InvalidArgument("maxAgeMs must be 0 to 60000")),
    }
}

/// Whether a tag of the table can be named over MCP. Others are left out.
pub fn is_tag_id(id: &str) -> bool {
    let chars = id.chars().count();
    (1..=MAX_ID_CHARS).contains(&chars) && !id.chars().any(is_unsafe_char)
}

/// Control characters, and those that hide text or change its direction.
fn is_unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{AD}' | '\u{61C}' | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'
            | '\u{E0000}'..='\u{E0FFF}')
}

pub fn clean_text(text: &str, limit: usize) -> String {
    text.chars()
        .map(|c| if is_unsafe_char(c) { ' ' } else { c })
        .take(limit)
        .collect()
}
