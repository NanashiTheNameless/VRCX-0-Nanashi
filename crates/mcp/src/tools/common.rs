use std::borrow::Cow;

use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDateTime, TimeZone, Utc};
use rmcp::model::CallToolResult;
use rmcp::schemars;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use vrcx_0_contracts::social_aggregates;

use crate::runtime::McpRuntime;
use vrcx_0_core::OwnerId;

pub(super) fn deserialize_optional_bool<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    match Value::deserialize(deserializer)? {
        Value::Null => Ok(None),
        Value::Bool(value) => Ok(Some(value)),
        Value::String(value) => match value.trim() {
            text if text.eq_ignore_ascii_case("true") => Ok(Some(true)),
            text if text.eq_ignore_ascii_case("false") => Ok(Some(false)),
            _ => Err(serde::de::Error::custom(
                "expected a boolean or a true/false string",
            )),
        },
        _ => Err(serde::de::Error::custom(
            "expected a boolean or a true/false string",
        )),
    }
}

pub(super) fn enum_token(value: &str) -> String {
    value
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

pub(super) fn deserialize_lenient_enum<'de, D, T>(
    deserializer: D,
    expected: &'static [&'static str],
    parse: impl FnOnce(&str) -> Option<T>,
) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default,
{
    let Some(raw) = Option::<String>::deserialize(deserializer)? else {
        return Ok(T::default());
    };
    let token = enum_token(&raw);
    if token.is_empty() {
        return Ok(T::default());
    }
    parse(&token).ok_or_else(|| serde::de::Error::unknown_variant(raw.trim(), expected))
}

#[derive(Clone, Debug, Default)]
pub(super) struct TimeWindowParams {
    pub(super) from: Option<String>,
    pub(super) to: Option<String>,
    source: Option<Value>,
}

impl TimeWindowParams {
    /// Re-resolves calendar forms in the caller's fixed UTC offset when a tool
    /// passes one. Without it the window keeps the user's display timezone.
    pub(super) fn in_utc_offset(self, utc_offset_minutes: Option<i64>) -> Result<Self, String> {
        let Some(offset) = utc_offset_minutes
            .filter(|minutes| *minutes != 0)
            .and_then(|minutes| i32::try_from(minutes.checked_mul(60)?).ok())
            .and_then(FixedOffset::east_opt)
        else {
            return Ok(self);
        };
        let Some(source) = self.source else {
            return Ok(self);
        };
        let mut window = time_window_from_value_at(&source, Utc::now().with_timezone(&offset))?;
        window.source = Some(source);
        Ok(window)
    }
}

impl schemars::JsonSchema for TimeWindowParams {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "TimeWindow".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "oneOf": [
                {
                    "type": "string",
                    "description": "90d, this week, last month, this year, 2026, 2026-10, 2026-10-18, 2026-11-01/2026-11-29 (both end days included) or all; calendar forms use the user's local calendar, or utcOffsetMinutes when the tool has it."
                },
                {
                    "type": "integer",
                    "minimum": 1000,
                    "maximum": 9998,
                    "description": "Calendar year, e.g. 2026, in the user's local calendar."
                },
                {
                    "type": "object",
                    "properties": {
                        "from": { "type": ["string", "null"] },
                        "to": { "type": ["string", "null"] }
                    },
                    "additionalProperties": false
                }
            ]
        })
    }
}

impl<'de> Deserialize<'de> for TimeWindowParams {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        let mut window = time_window_from_value(&value).map_err(serde::de::Error::custom)?;
        window.source = Some(value);
        Ok(window)
    }
}

impl From<TimeWindowParams> for social_aggregates::TimeWindow {
    fn from(value: TimeWindowParams) -> Self {
        Self {
            from: value.from,
            to: value.to,
        }
    }
}

/// Resolve a `timeWindow` argument. Calendar periods ("today", "this week",
/// "last month", a year, a bare date) follow the user's local calendar - the
/// tools run on the user's machine - and are returned as UTC bounds.
fn time_window_from_value(value: &Value) -> Result<TimeWindowParams, String> {
    time_window_from_value_at(
        value,
        Utc::now().with_timezone(&vrcx_0_core::time::DisplayTimeZone),
    )
}

fn time_window_from_value_at<Tz: TimeZone>(
    value: &Value,
    now: DateTime<Tz>,
) -> Result<TimeWindowParams, String> {
    match value {
        Value::String(text) => parse_relative_window(text, now),
        Value::Number(year) => year
            .as_i64()
            .ok_or_else(|| "timeWindow calendar year must be an integer".to_string())
            .and_then(|year| calendar_year_window(year, &now.timezone())),
        Value::Object(map) => {
            if let Some(field) = map.keys().find(|field| *field != "from" && *field != "to") {
                return Err(format!("unknown timeWindow field '{field}'"));
            }
            Ok(TimeWindowParams {
                from: time_window_bound(map.get("from"), "from", &now)?,
                to: time_window_bound(map.get("to"), "to", &now)?,
                source: None,
            })
        }
        _ => Err(
            "timeWindow must be a relative string, calendar year integer, or an object with from/to bounds"
                .into(),
        ),
    }
}

fn time_window_bound<Tz: TimeZone>(
    value: Option<&Value>,
    field: &str,
    now: &DateTime<Tz>,
) -> Result<Option<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => normalize_time_bound(value, now),
        Some(_) => Err(format!("timeWindow.{field} must be a string or null")),
    }
}

/// A local wall-clock time as a UTC RFC3339 bound. In a DST gap the earliest
/// valid instant is used; `None` only if the time cannot exist at all.
fn local_to_utc<Tz: TimeZone>(tz: &Tz, naive: &NaiveDateTime) -> Option<DateTime<Utc>> {
    tz.from_local_datetime(naive)
        .earliest()
        .or_else(|| {
            tz.from_local_datetime(&(*naive + Duration::hours(1)))
                .earliest()
        })
        .map(|dt| dt.with_timezone(&Utc))
}

fn normalize_time_bound<Tz: TimeZone>(
    raw: &str,
    now: &DateTime<Tz>,
) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if DateTime::parse_from_rfc3339(trimmed).is_ok() {
        return Ok(Some(trimmed.to_string()));
    }
    let lowered = trimmed.to_ascii_lowercase();
    if lowered == "now" {
        return Ok(Some(now.with_timezone(&Utc).to_rfc3339()));
    }
    if lowered == "today" {
        return Ok(Some(start_of_day(now).to_rfc3339()));
    }
    let tz = now.timezone();
    if let Ok(date) = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        let naive = date.and_time(chrono::NaiveTime::MIN);
        if let Some(utc) = local_to_utc(&tz, &naive) {
            return Ok(Some(utc.to_rfc3339()));
        }
    }
    for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            if let Some(utc) = local_to_utc(&tz, &naive) {
                return Ok(Some(utc.to_rfc3339()));
            }
        }
    }
    if let Some(duration) = parse_duration(&lowered) {
        return Ok(Some((now.with_timezone(&Utc) - duration).to_rfc3339()));
    }
    Err(format!("unrecognized timeWindow bound '{raw}'"))
}

fn parse_relative_window<Tz: TimeZone>(
    text: &str,
    now: DateTime<Tz>,
) -> Result<TimeWindowParams, String> {
    let normalized = text.trim().to_ascii_lowercase();
    if normalized.len() == 4 && normalized.chars().all(|ch| ch.is_ascii_digit()) {
        return normalized
            .parse::<i64>()
            .map_err(|_| format!("unrecognized timeWindow string '{text}'"))
            .and_then(|year| calendar_year_window(year, &now.timezone()));
    }
    if let Ok(date) = chrono::NaiveDate::parse_from_str(&normalized, "%Y-%m-%d") {
        return calendar_day_window(date, &now.timezone());
    }
    if normalized.len() == 7 && normalized.as_bytes()[4] == b'-' {
        if let Ok(date) = chrono::NaiveDate::parse_from_str(&format!("{normalized}-01"), "%Y-%m-%d")
        {
            return calendar_month_window(date, &now.timezone());
        }
    }
    let rfc = |dt: DateTime<Utc>| Some(dt.to_rfc3339());
    let window = |from, to| TimeWindowParams {
        from,
        to,
        source: None,
    };

    match normalized.as_str() {
        "" | "all" | "all time" | "alltime" | "all history" | "all-history" | "entire history"
        | "any" | "anytime" | "ever" | "always" | "so far" | "forever" | "lifetime" => {
            return Ok(TimeWindowParams::default());
        }
        "today" => return Ok(window(rfc(start_of_day(&now)), None)),
        "yesterday" => {
            let yesterday = now.clone() - Duration::days(1);
            return Ok(window(
                rfc(start_of_day(&yesterday)),
                rfc(start_of_day(&now)),
            ));
        }
        "this week" | "week" => return Ok(window(rfc(start_of_week(&now)), None)),
        "last week" | "past week" | "previous week" => {
            let last = now.clone() - Duration::days(7);
            return Ok(window(rfc(start_of_week(&last)), rfc(start_of_week(&now))));
        }
        "this month" | "month" => return Ok(window(rfc(start_of_month(&now)), None)),
        "last month" | "past month" | "previous month" => {
            return Ok(window(
                rfc(start_of_prev_month(&now)),
                rfc(start_of_month(&now)),
            ));
        }
        "this year" | "year" => {
            return calendar_year_window(i64::from(now.year()), &now.timezone());
        }
        "last year" | "past year" | "previous year" => {
            return calendar_year_window(i64::from(now.year()) - 1, &now.timezone());
        }
        _ => {}
    }

    if let Some(window) = parse_range_window(text.trim(), &now) {
        return window;
    }

    if let Some(window) = parse_rolling_window(&normalized, now.with_timezone(&Utc)) {
        return Ok(window);
    }

    Err(format!("unrecognized timeWindow string '{text}'"))
}

const RANGE_SEPARATORS: [&str; 10] = [
    " to ",
    " until ",
    " through ",
    " and ",
    "..",
    "/",
    "~",
    " - ",
    "\u{2013}",
    "\u{2014}",
];

fn parse_range_window<Tz: TimeZone>(
    text: &str,
    now: &DateTime<Tz>,
) -> Option<Result<TimeWindowParams, String>> {
    let lowered = text.to_ascii_lowercase();
    let start = ["from ", "between "]
        .iter()
        .find(|prefix| lowered.starts_with(*prefix))
        .map_or(0, |prefix| prefix.len());
    let body = &lowered[start..];
    let (index, separator) = RANGE_SEPARATORS
        .iter()
        .find_map(|separator| body.find(separator).map(|index| (index, *separator)))?;
    let left = text[start..start + index].trim();
    let right = text[start + index + separator.len()..].trim();
    if left.is_empty() || right.is_empty() {
        return None;
    }
    Some(range_bound(left, now, true).and_then(|from| {
        Ok(TimeWindowParams {
            from,
            to: range_bound(right, now, false)?,
            source: None,
        })
    }))
}

fn range_bound<Tz: TimeZone>(
    text: &str,
    now: &DateTime<Tz>,
    is_start: bool,
) -> Result<Option<String>, String> {
    let is_calendar = text.len() <= 10
        && text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        && text.chars().all(|ch| ch.is_ascii_digit() || ch == '-');
    if !is_calendar {
        return normalize_time_bound(text, now);
    }
    let window = parse_relative_window(text, now.clone())?;
    Ok(if is_start { window.from } else { window.to })
}

fn calendar_year_window<Tz: TimeZone>(year: i64, tz: &Tz) -> Result<TimeWindowParams, String> {
    let year = i32::try_from(year)
        .ok()
        .filter(|year| (1000..=9998).contains(year))
        .ok_or_else(|| "timeWindow calendar year must be between 1000 and 9998".to_string())?;
    let jan_first = |year: i32| {
        chrono::NaiveDate::from_ymd_opt(year, 1, 1)
            .map(|date| date.and_time(chrono::NaiveTime::MIN))
            .and_then(|naive| local_to_utc(tz, &naive))
            .ok_or_else(|| "timeWindow calendar year is out of range".to_string())
    };
    let from = jan_first(year)?;
    let to = jan_first(year + 1)?;
    Ok(TimeWindowParams {
        from: Some(from.to_rfc3339()),
        to: Some(to.to_rfc3339()),
        source: None,
    })
}

fn calendar_day_window<Tz: TimeZone>(
    date: chrono::NaiveDate,
    tz: &Tz,
) -> Result<TimeWindowParams, String> {
    let next = date
        .succ_opt()
        .ok_or_else(|| "timeWindow calendar day is out of range".to_string())?;
    local_date_range_window(date, next, tz)
}

fn calendar_month_window<Tz: TimeZone>(
    first_day: chrono::NaiveDate,
    tz: &Tz,
) -> Result<TimeWindowParams, String> {
    let next = first_day
        .checked_add_months(chrono::Months::new(1))
        .ok_or_else(|| "timeWindow calendar month is out of range".to_string())?;
    local_date_range_window(first_day, next, tz)
}

fn local_date_range_window<Tz: TimeZone>(
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
    tz: &Tz,
) -> Result<TimeWindowParams, String> {
    let start_of = |day: chrono::NaiveDate| {
        let local_midnight = day.and_time(chrono::NaiveTime::MIN);
        local_to_utc(tz, &local_midnight)
            .ok_or_else(|| "timeWindow calendar day is out of range".to_string())
    };
    Ok(TimeWindowParams {
        from: Some(start_of(from)?.to_rfc3339()),
        to: Some(start_of(to)?.to_rfc3339()),
        source: None,
    })
}

fn parse_rolling_window(text: &str, now: DateTime<Utc>) -> Option<TimeWindowParams> {
    let duration = parse_duration(text)?;
    Some(TimeWindowParams {
        from: Some((now - duration).to_rfc3339()),
        to: None,
        source: None,
    })
}

/// Parse a duration from word forms (`7 days`, `last 3 weeks`) or compact forms
/// (`7d`, `2w`, `3mo`, `24h`, `1y`). Bare `m` is read as months - the common
/// intent for social-history windows. `text` is expected to be lowercased.
fn parse_duration(text: &str) -> Option<Duration> {
    let number: i64 = text
        .split(|ch: char| !ch.is_ascii_digit())
        .find(|token| !token.is_empty())
        .and_then(|token| token.parse().ok())?;
    let compact = compact_unit(text);
    if text.contains("hour") || compact == Some('h') {
        Some(Duration::hours(number))
    } else if text.contains("week") || compact == Some('w') {
        Some(Duration::days(number * 7))
    } else if text.contains("mo") || compact == Some('m') {
        Some(Duration::days(number * 30))
    } else if text.contains("year") || compact == Some('y') {
        Some(Duration::days(number * 365))
    } else if text.contains("day") || compact == Some('d') {
        Some(Duration::days(number))
    } else {
        None
    }
}

/// First alphabetic character that immediately follows a digit, e.g. `d` in
/// `7d`. Used to read compact duration units.
fn compact_unit(text: &str) -> Option<char> {
    let mut seen_digit = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            seen_digit = true;
        } else if seen_digit && ch.is_ascii_alphabetic() {
            return Some(ch);
        }
    }
    None
}

/// Local midnight at the start of `date`'s day in `now`'s timezone, in UTC.
fn local_midnight<Tz: TimeZone>(now: &DateTime<Tz>, date: chrono::NaiveDate) -> DateTime<Utc> {
    local_to_utc(&now.timezone(), &date.and_time(chrono::NaiveTime::MIN))
        .unwrap_or_else(|| now.with_timezone(&Utc))
}

fn start_of_day<Tz: TimeZone>(now: &DateTime<Tz>) -> DateTime<Utc> {
    local_midnight(now, now.date_naive())
}

/// Weeks start on Monday.
fn start_of_week<Tz: TimeZone>(now: &DateTime<Tz>) -> DateTime<Utc> {
    let days = now.weekday().num_days_from_monday() as i64;
    local_midnight(now, now.date_naive() - Duration::days(days))
}

fn start_of_month<Tz: TimeZone>(now: &DateTime<Tz>) -> DateTime<Utc> {
    let first = now.date_naive().with_day(1).unwrap_or(now.date_naive());
    local_midnight(now, first)
}

fn start_of_prev_month<Tz: TimeZone>(now: &DateTime<Tz>) -> DateTime<Utc> {
    let first = now.date_naive().with_day(1).unwrap_or(now.date_naive());
    let last_of_prev = first - Duration::days(1);
    local_midnight(now, last_of_prev.with_day(1).unwrap_or(last_of_prev))
}
pub(super) struct TimeWindowBoundsMs {
    pub(super) from: Option<i64>,
    pub(super) to: Option<i64>,
}
pub(super) fn time_window_bounds_ms(
    time_window: &social_aggregates::TimeWindow,
) -> Result<TimeWindowBoundsMs, String> {
    Ok(TimeWindowBoundsMs {
        from: time_window
            .from
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(parse_rfc3339_ms)
            .transpose()?,
        to: time_window
            .to
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(parse_rfc3339_ms)
            .transpose()?,
    })
}

fn parse_rfc3339_ms(value: &str) -> Result<i64, String> {
    DateTime::parse_from_rfc3339(value)
        .map(|value| value.timestamp_millis())
        .map_err(|error| format!("invalid RFC3339 time '{value}': {error}"))
}

pub(super) fn rfc3339_z(value: DateTime<Utc>) -> String {
    value.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub(super) fn ms_to_rfc3339_z(millis: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(millis)
        .map(rfc3339_z)
        .unwrap_or_default()
}

pub(super) enum TargetResolution {
    Resolved {
        user_id: String,
        echo: Option<ResolvedUserEcho>,
    },
    Ambiguous(Vec<social_aggregates::ResolvedUserRow>),
    NotFound,
}

pub(super) struct ResolvedTarget {
    pub(super) user_id: String,
    pub(super) echo: Option<ResolvedUserEcho>,
}

pub(super) enum TargetResolutionOutcome {
    Resolved(ResolvedTarget),
    ToolResult(CallToolResult),
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(super) struct ResolvedUserEcho {
    user_id: String,
    display_name: String,
    is_friend: bool,
}

impl ResolvedUserEcho {
    fn from_row(row: &social_aggregates::ResolvedUserRow) -> Self {
        Self {
            user_id: row.user_id.clone(),
            display_name: row.display_name.clone(),
            is_friend: row.is_friend,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WithResolution<T: Serialize> {
    #[serde(flatten)]
    pub(super) inner: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) resolved_user: Option<ResolvedUserEcho>,
}

pub(super) fn resolve_target(
    runtime: &McpRuntime,
    value: &str,
) -> Result<TargetResolution, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(TargetResolution::NotFound);
    }
    if value.starts_with("usr_") {
        return Ok(TargetResolution::Resolved {
            user_id: value.to_string(),
            echo: None,
        });
    }
    let owner_user_id = require_current_user_id(runtime)?;
    let rows = runtime
        .social_history_queries
        .resolve_user(social_aggregates::ResolveUserInput {
            owner_user_id: owner_user_id.clone(),
            name_query: value.to_string(),
            limit: Some(5),
            exclude_friends: false,
        })
        .map_err(map_application_query_error)?
        .rows;
    Ok(resolve_target_from_candidates(value, rows))
}

pub(super) fn resolve_target_or_result(
    runtime: &McpRuntime,
    value: &str,
) -> Result<TargetResolutionOutcome, String> {
    match resolve_target(runtime, value)? {
        TargetResolution::Resolved { user_id, echo } => {
            Ok(TargetResolutionOutcome::Resolved(ResolvedTarget {
                user_id,
                echo,
            }))
        }
        TargetResolution::Ambiguous(candidates) => Ok(TargetResolutionOutcome::ToolResult(
            disambiguation_result(value, candidates)?,
        )),
        TargetResolution::NotFound => Ok(TargetResolutionOutcome::ToolResult(not_found_result(
            value,
        )?)),
    }
}

pub(super) fn resolve_optional_target_or_result(
    runtime: &McpRuntime,
    value: Option<&str>,
) -> Result<Option<TargetResolutionOutcome>, String> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    resolve_target_or_result(runtime, value).map(Some)
}

fn resolve_target_from_candidates(
    query: &str,
    rows: Vec<social_aggregates::ResolvedUserRow>,
) -> TargetResolution {
    let Some(top) = rows.first() else {
        return TargetResolution::NotFound;
    };
    if rows.len() == 1 || confident_target(query, &rows) {
        return TargetResolution::Resolved {
            user_id: top.user_id.clone(),
            echo: Some(ResolvedUserEcho::from_row(top)),
        };
    }
    TargetResolution::Ambiguous(rows)
}

fn confident_target(query: &str, rows: &[social_aggregates::ResolvedUserRow]) -> bool {
    let Some(top) = rows.first() else {
        return false;
    };
    let Some(second) = rows.get(1) else {
        return true;
    };
    if is_exact_name_match(top, query) && !is_exact_name_match(second, query) {
        return true;
    }
    if top.is_friend && !second.is_friend {
        return true;
    }
    top.encounter_count >= second.encounter_count.max(1).saturating_mul(3)
}

fn is_exact_name_match(row: &social_aggregates::ResolvedUserRow, query: &str) -> bool {
    row.display_name.eq_ignore_ascii_case(query) || row.matched_name.eq_ignore_ascii_case(query)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DisambiguationOutput {
    needs_disambiguation: bool,
    query: String,
    candidates: Vec<social_aggregates::ResolvedUserRow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NotFoundOutput {
    not_found: bool,
    query: String,
    summary: String,
}

pub(super) fn disambiguation_result(
    query: &str,
    candidates: Vec<social_aggregates::ResolvedUserRow>,
) -> Result<CallToolResult, String> {
    structured_result(DisambiguationOutput {
        needs_disambiguation: true,
        query: query.to_string(),
        candidates,
    })
}

pub(super) fn not_found_result(query: &str) -> Result<CallToolResult, String> {
    structured_result(NotFoundOutput {
        not_found: true,
        query: query.to_string(),
        summary: not_found_summary(query),
    })
}

pub(super) fn not_found_summary(query: &str) -> String {
    format!(
        "No one matching \"{query}\" appears in this profile's local history. That is the answer: say so, and do not search for the name with other tools."
    )
}

pub(super) fn map_application_query_error(error: vrcx_0_application_core::Error) -> String {
    match error {
        vrcx_0_application_core::Error::PersistenceInvalidData(message) => message,
        other => {
            tracing::warn!("MCP persistence query failed: {other}");
            "internal data error while reading local VRCX-0-Nanashi data".into()
        }
    }
}

pub(super) fn structured_result(value: impl Serialize) -> Result<CallToolResult, String> {
    serde_json::to_value(value)
        .map(CallToolResult::structured)
        .map_err(|error| format!("serialize MCP tool result: {error}"))
}

pub(super) fn application_query_result<T: Serialize>(
    result: vrcx_0_application_core::Result<T>,
) -> Result<CallToolResult, String> {
    match result {
        Ok(value) => structured_result(value),
        Err(vrcx_0_application_core::Error::PersistenceInvalidData(message)) => Err(message),
        Err(error) => {
            tracing::warn!("MCP social query failed: {error}");
            Err("internal data error while reading local VRCX-0-Nanashi data".into())
        }
    }
}

pub(super) fn require_current_user_id(runtime: &McpRuntime) -> Result<OwnerId, String> {
    runtime
        .current_user_id()
        .filter(|value| !value.trim().is_empty())
        .map(OwnerId::new)
        .ok_or_else(|| {
            "This tool requires an active realtime VRChat session (current user unknown).".into()
        })
}

#[cfg(test)]
mod time_window_tests {
    use super::*;

    fn resolved_user(
        user_id: &str,
        display_name: &str,
        is_friend: bool,
        encounter_count: i64,
    ) -> social_aggregates::ResolvedUserRow {
        social_aggregates::ResolvedUserRow {
            user_id: user_id.into(),
            display_name: display_name.into(),
            matched_name: display_name.into(),
            is_friend,
            encounter_count,
            last_seen: "2026-06-01T10:00:00Z".into(),
        }
    }

    #[test]
    fn parses_object_form() {
        for value in [
            serde_json::json!({ "from": "2026-01-01T00:00:00Z", "to": null }),
            serde_json::json!({ "from": "2026-01-01T00:00:00Z" }),
        ] {
            let window = time_window_from_value(&value).unwrap();
            assert_eq!(window.from.as_deref(), Some("2026-01-01T00:00:00Z"));
            assert_eq!(window.to, None);
        }
    }

    #[test]
    fn relative_strings_produce_a_lower_bound() {
        for phrase in [
            "today",
            "this week",
            "last month",
            "last 7 days",
            "past 3 weeks",
        ] {
            let window = time_window_from_value(&serde_json::json!(phrase)).unwrap();
            assert!(window.from.is_some(), "{phrase} should set a lower bound");
        }
    }

    #[test]
    fn calendar_year_forms_produce_exact_bounds() {
        for value in [serde_json::json!("2026"), serde_json::json!(2026)] {
            let window = time_window_from_value_at(&value, Utc::now()).unwrap();
            assert_eq!(window.from.as_deref(), Some("2026-01-01T00:00:00+00:00"));
            assert_eq!(window.to.as_deref(), Some("2027-01-01T00:00:00+00:00"));
        }
    }

    /// 20:30 on Monday 2026-09-28 at UTC-5 is already 01:30 on Tuesday in UTC.
    fn evening_at_utc_minus_5() -> DateTime<chrono::FixedOffset> {
        DateTime::parse_from_rfc3339("2026-09-28T20:30:00-05:00").unwrap()
    }

    fn resolve(value: serde_json::Value) -> (Option<String>, Option<String>) {
        let window = time_window_from_value_at(&value, evening_at_utc_minus_5()).unwrap();
        (window.from, window.to)
    }

    fn utc(text: &str) -> Option<String> {
        Some(
            DateTime::parse_from_rfc3339(text)
                .unwrap()
                .with_timezone(&Utc)
                .to_rfc3339(),
        )
    }

    #[test]
    fn calendar_windows_follow_the_local_day_not_utc() {
        // Local Monday starts at 05:00 UTC; UTC would already say Tuesday.
        assert_eq!(
            resolve(serde_json::json!("today")),
            (utc("2026-09-28T05:00:00Z"), None)
        );
        assert_eq!(
            resolve(serde_json::json!("yesterday")),
            (utc("2026-09-27T05:00:00Z"), utc("2026-09-28T05:00:00Z"))
        );
        // 2026-09-28 is a Monday, so this week starts today.
        assert_eq!(
            resolve(serde_json::json!("this week")),
            (utc("2026-09-28T05:00:00Z"), None)
        );
        assert_eq!(
            resolve(serde_json::json!("last week")),
            (utc("2026-09-21T05:00:00Z"), utc("2026-09-28T05:00:00Z"))
        );
        assert_eq!(
            resolve(serde_json::json!("last month")),
            (utc("2026-08-01T05:00:00Z"), utc("2026-09-01T05:00:00Z"))
        );
        assert_eq!(
            resolve(serde_json::json!(2026)),
            (utc("2026-01-01T05:00:00Z"), utc("2027-01-01T05:00:00Z"))
        );
        assert_eq!(
            resolve(serde_json::json!("last year")),
            (utc("2025-01-01T05:00:00Z"), utc("2026-01-01T05:00:00Z"))
        );
        assert_eq!(
            resolve(serde_json::json!({ "from": "2026-09-01", "to": "2026-09-01T12:00:00" })),
            (utc("2026-09-01T05:00:00Z"), utc("2026-09-01T17:00:00Z"))
        );
    }

    #[test]
    fn rolling_windows_and_explicit_instants_do_not_shift() {
        let (from, to) = resolve(serde_json::json!("24h"));
        assert_eq!(from, utc("2026-09-28T01:30:00Z"));
        assert_eq!(to, None);
        assert_eq!(
            resolve(serde_json::json!({ "from": "2026-09-01T00:00:00Z" }))
                .0
                .as_deref(),
            Some("2026-09-01T00:00:00Z")
        );
    }

    #[test]
    fn calendar_day_string_follows_the_local_calendar() {
        assert_eq!(
            resolve(serde_json::json!("2026-09-28")),
            (utc("2026-09-28T05:00:00Z"), utc("2026-09-29T05:00:00Z"))
        );
    }

    #[test]
    fn calendar_month_string_covers_that_month() {
        let window = time_window_from_value_at(&serde_json::json!("2026-10"), Utc::now()).unwrap();
        assert_eq!(window.from.as_deref(), Some("2026-10-01T00:00:00+00:00"));
        assert_eq!(window.to.as_deref(), Some("2026-11-01T00:00:00+00:00"));

        let window = time_window_from_value_at(&serde_json::json!("2026-12"), Utc::now()).unwrap();
        assert_eq!(window.from.as_deref(), Some("2026-12-01T00:00:00+00:00"));
        assert_eq!(window.to.as_deref(), Some("2027-01-01T00:00:00+00:00"));
    }

    #[test]
    fn calendar_month_string_follows_the_local_calendar() {
        assert_eq!(
            resolve(serde_json::json!("2026-09")),
            (utc("2026-09-01T05:00:00Z"), utc("2026-10-01T05:00:00Z"))
        );
    }

    #[test]
    fn invalid_calendar_month_is_rejected() {
        let error = time_window_from_value(&serde_json::json!("2026-13")).unwrap_err();
        assert!(error.contains("unrecognized timeWindow string"));
    }

    #[test]
    fn this_and_last_year_cover_whole_years() {
        let now = Utc::now();
        let year = now.year();
        for (phrase, expected) in [
            ("this year", year),
            ("This Year", year),
            ("last year", year - 1),
            ("previous year", year - 1),
        ] {
            let window = time_window_from_value_at(&serde_json::json!(phrase), now).unwrap();
            assert_eq!(
                window.from,
                Some(format!("{expected}-01-01T00:00:00+00:00")),
                "{phrase}"
            );
            assert_eq!(
                window.to,
                Some(format!("{}-01-01T00:00:00+00:00", expected + 1)),
                "{phrase}"
            );
        }
    }

    #[test]
    fn invalid_calendar_year_forms_fail_closed() {
        for value in [
            serde_json::json!(9999),
            serde_json::json!("9999"),
            serde_json::json!(2026.5),
        ] {
            let error = time_window_from_value(&value).unwrap_err();
            assert!(error.contains("calendar year"));
        }
    }

    #[test]
    fn all_history_phrases_stay_empty() {
        for phrase in ["all", "all time", "ever", ""] {
            let window = time_window_from_value(&serde_json::json!(phrase)).unwrap();
            assert!(
                window.from.is_none() && window.to.is_none(),
                "{phrase} should be unbounded"
            );
        }
    }

    #[test]
    fn date_range_strings_cover_both_end_days() {
        for phrase in [
            "2026-11-01/2026-11-29",
            "2026-11-01 to 2026-11-29",
            "from 2026-11-01 to 2026-11-29",
            "between 2026-11-01 and 2026-11-29",
            "2026-11-01..2026-11-29",
            "2026-11-01 ~ 2026-11-29",
        ] {
            let window = time_window_from_value_at(&serde_json::json!(phrase), Utc::now()).unwrap();
            assert_eq!(
                window.from.as_deref(),
                Some("2026-11-01T00:00:00+00:00"),
                "{phrase}"
            );
            assert_eq!(
                window.to.as_deref(),
                Some("2026-11-30T00:00:00+00:00"),
                "{phrase}"
            );
        }
    }

    #[test]
    fn range_strings_accept_months_and_exact_timestamps() {
        let window =
            time_window_from_value_at(&serde_json::json!("2026-10 to 2026-11"), Utc::now())
                .unwrap();
        assert_eq!(window.from.as_deref(), Some("2026-10-01T00:00:00+00:00"));
        assert_eq!(window.to.as_deref(), Some("2026-12-01T00:00:00+00:00"));

        let window = time_window_from_value_at(
            &serde_json::json!("2026-11-01T08:00:00Z/2026-11-01T20:00:00Z"),
            Utc::now(),
        )
        .unwrap();
        assert_eq!(window.from.as_deref(), Some("2026-11-01T08:00:00Z"));
        assert_eq!(window.to.as_deref(), Some("2026-11-01T20:00:00Z"));
    }

    #[test]
    fn date_range_string_follows_the_local_calendar() {
        assert_eq!(
            resolve(serde_json::json!("2026-09-01/2026-09-28")),
            (utc("2026-09-01T05:00:00Z"), utc("2026-09-29T05:00:00Z"))
        );
    }

    #[test]
    fn range_string_honours_utc_offset() {
        let params: TimeWindowParams =
            serde_json::from_value(serde_json::json!("2026-11-01/2026-11-29")).unwrap();
        let window = params.in_utc_offset(Some(540)).unwrap();
        assert_eq!(window.from.as_deref(), Some("2026-10-31T15:00:00+00:00"));
        assert_eq!(window.to.as_deref(), Some("2026-11-29T15:00:00+00:00"));
    }

    #[test]
    fn range_string_with_bad_bound_is_rejected() {
        let error =
            time_window_from_value(&serde_json::json!("2026-11-01 to someday")).unwrap_err();
        assert!(error.contains("unrecognized timeWindow bound"));
    }

    #[test]
    fn unknown_string_is_rejected() {
        let error = time_window_from_value(&serde_json::json!("whenever-ish")).unwrap_err();
        assert!(error.contains("unrecognized timeWindow string"));
    }

    #[test]
    fn object_bounds_are_coerced_to_rfc3339() {
        // Shorthand, date-only, and "now" must all become valid RFC3339.
        for value in [
            serde_json::json!({ "from": "7d" }),
            serde_json::json!({ "from": "7d", "to": "now" }),
            serde_json::json!({ "from": "2025-07-11", "to": "2025-07-18" }),
            serde_json::json!({ "from": "2025-07-11T10:00:00" }),
        ] {
            let window = time_window_from_value(&value).unwrap();
            for bound in [window.from.as_deref(), window.to.as_deref()]
                .into_iter()
                .flatten()
            {
                assert!(
                    DateTime::parse_from_rfc3339(bound).is_ok(),
                    "bound '{bound}' should be valid RFC3339"
                );
            }
            assert!(
                window.from.is_some(),
                "from bound should be set for {value}"
            );
        }
    }

    #[test]
    fn invalid_object_values_are_rejected() {
        let value = serde_json::json!({ "from": "soon", "to": "2025-07-18" });
        assert!(time_window_from_value(&value)
            .unwrap_err()
            .contains("unrecognized timeWindow bound"));
        assert!(time_window_from_value(&serde_json::json!({ "from": 7 }))
            .unwrap_err()
            .contains("timeWindow.from must be a string or null"));
        assert!(
            time_window_from_value(&serde_json::json!({ "since": "7d" }))
                .unwrap_err()
                .contains("unknown timeWindow field")
        );
    }

    #[test]
    fn target_resolution_prefers_exact_name_over_non_exact_candidate() {
        let resolution = resolve_target_from_candidates(
            "Alice",
            vec![
                resolved_user("usr_alice", "Alice", false, 1),
                resolved_user("usr_alias", "Alice Clone", false, 30),
            ],
        );

        match resolution {
            TargetResolution::Resolved { user_id, echo } => {
                assert_eq!(user_id, "usr_alice");
                assert_eq!(echo.unwrap().display_name, "Alice");
            }
            _ => panic!("expected confident resolution"),
        }
    }

    #[test]
    fn target_resolution_returns_ambiguous_for_close_candidates() {
        let resolution = resolve_target_from_candidates(
            "Ali",
            vec![
                resolved_user("usr_alice", "Alice", false, 2),
                resolved_user("usr_ally", "Ally", false, 2),
            ],
        );

        match resolution {
            TargetResolution::Ambiguous(candidates) => assert_eq!(candidates.len(), 2),
            _ => panic!("expected disambiguation"),
        }
    }
}
