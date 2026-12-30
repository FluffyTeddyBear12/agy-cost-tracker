use chrono::{DateTime, Datelike, Local, NaiveDate, Timelike};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Today,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Cost,
    Tokens,
    #[allow(dead_code)]
    Subagents,
    Recent,
}

#[derive(Debug, Deserialize, Default)]
struct LedgerFile {
    #[serde(default, rename = "updatedAt")]
    updated_at: Option<String>,
    #[serde(default)]
    conversations: HashMap<String, ConversationEntry>,
}

#[derive(Debug, Deserialize, Default)]
struct ConversationEntry {
    #[serde(default)]
    conversation_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    first_seen_at: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    own_input_tokens: Option<u64>,
    #[serde(default)]
    own_output_tokens: Option<u64>,
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cache_read_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    total_tokens: Option<u64>,
    #[serde(default)]
    own_usd: Option<f64>,
    #[serde(default)]
    subagent_usd: f64,
    #[serde(default)]
    total_usd: f64,
    #[serde(default)]
    subagents: HashMap<String, SubagentEntry>,
}

#[derive(Debug, Deserialize, Default)]
struct SubagentEntry {
    #[serde(default)]
    model: String,
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cache_read_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    total_usd: f64,
    #[serde(default)]
    updated_at: String,
}

#[derive(Debug, Clone)]
pub struct SubagentRow {
    pub id: String,
    pub model: String,
    pub input_tokens: u64,
    #[allow(dead_code)]
    pub cache_read_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub total_usd: f64,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct ChatRow {
    pub id: String,
    pub title: String,
    pub model: String,
    pub model_family: String,
    pub source_exact: bool,
    #[allow(dead_code)]
    pub first_seen_at: String,
    pub updated_at: String,
    pub date_local: String,
    pub hour_local: Option<u32>,
    pub day_local: Option<u32>,
    pub own_input_tokens: u64,
    pub own_output_tokens: u64,
    pub input_tokens: u64,
    #[allow(dead_code)]
    pub cache_read_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub own_usd: f64,
    pub subagent_usd: f64,
    pub total_usd: f64,
    pub subagents: Vec<SubagentRow>,
}

#[derive(Debug, Clone)]
pub struct ModelStat {
    pub model: String,
    pub total_usd: f64,
    #[allow(dead_code)]
    pub own_usd: f64,
    #[allow(dead_code)]
    pub subagent_usd: f64,
    #[allow(dead_code)]
    pub input_tokens: u64,
    #[allow(dead_code)]
    pub output_tokens: u64,
    #[allow(dead_code)]
    pub total_tokens: u64,
    #[allow(dead_code)]
    pub threads: usize,
    #[allow(dead_code)]
    pub share_pct: f64,
    #[allow(dead_code)]
    pub usd_per_1m: f64,
}

#[derive(Debug, Clone)]
pub struct TimeBucket {
    pub label: String,
    #[allow(dead_code)]
    pub detail_label: String,
    #[allow(dead_code)]
    pub own_usd: f64,
    #[allow(dead_code)]
    pub subagent_usd: f64,
    pub total_usd: f64,
    #[allow(dead_code)]
    pub cumulative_usd: f64,
    #[allow(dead_code)]
    pub total_tokens: u64,
    #[allow(dead_code)]
    pub cumulative_tokens: u64,
    #[allow(dead_code)]
    pub events: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub total_tokens: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_usd: f64,
    #[allow(dead_code)]
    pub own_usd: f64,
    pub subagent_usd: f64,
    pub monthly_sub_usd: f64,
    pub value_multiple: f64,
    pub month_total_usd: f64,
    pub month_value_multiple: f64,
    pub root_chats: usize,
    pub subagent_threads: usize,
    pub today_count: usize,
    pub month_count: usize,
    #[allow(dead_code)]
    pub avg_usd_per_chat: f64,
    #[allow(dead_code)]
    pub avg_usd_per_1m_tokens: f64,
    #[allow(dead_code)]
    pub peak_label: String,
    #[allow(dead_code)]
    pub peak_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillingCycle {
    pub key: String,
    pub label: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub ledger_months: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DashboardData {
    pub month: String,
    pub period_label: String,
    pub billing_reset_day: u32,
    pub local_today: String,
    #[allow(dead_code)]
    pub available_months: Vec<String>,
    pub available_period_labels: Vec<(String, String)>,
    pub ledger_months: Vec<String>,
    pub updated_at: Option<String>,
    pub summary: Summary,
    pub conversations: Vec<ChatRow>,
    pub model_stats: Vec<ModelStat>,
    #[allow(dead_code)]
    pub hourly_buckets: Vec<TimeBucket>,
    #[allow(dead_code)]
    pub daily_buckets: Vec<TimeBucket>,
    #[allow(dead_code)]
    pub hourly_is_multi_day: bool,
    #[allow(dead_code)]
    pub ledger_mtime: Option<SystemTime>,
    pub ledger_mtimes: Vec<Option<SystemTime>>,
    pub config_mtime: Option<SystemTime>,
}

pub fn tracker_dir() -> PathBuf {
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".gemini").join("agy-cost-tracker")
}

pub fn config_path(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn ledger_path(dir: &Path, month: &str) -> PathBuf {
    dir.join(format!("ledger-{month}.json"))
}

pub fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

pub fn current_month_key() -> String {
    Local::now().format("%Y-%m").to_string()
}

#[allow(dead_code)]
pub fn local_today_key() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn list_available_months(dir: &Path) -> Vec<String> {
    let mut months: Vec<String> = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let rest = name.strip_prefix("ledger-")?.strip_suffix(".json")?;
            if is_valid_month(rest) {
                Some(rest.to_string())
            } else {
                None
            }
        })
        .collect();
    months.sort_by(|a, b| b.cmp(a));
    if months.is_empty() {
        months.push(current_month_key());
    }
    months
}

fn is_valid_month(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7
        && b[4] == b'-'
        && b[0..4].iter().all(|c| c.is_ascii_digit())
        && b[5..7].iter().all(|c| c.is_ascii_digit())
}

pub fn load_billing_reset_day(dir: &Path) -> u32 {
    let path = config_path(dir);
    let Ok(raw) = fs::read_to_string(path) else {
        return 1;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return 1;
    };
    val.get("billingResetDay")
        .and_then(|v| v.as_u64())
        .map(|d| (d as u32).clamp(1, 28))
        .unwrap_or(1)
}

fn shift_year_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let idx = (year * 12 + (month as i32 - 1)) + delta;
    let y = idx.div_euclid(12);
    let m = (idx.rem_euclid(12) + 1) as u32;
    (y, m)
}

fn last_day_of_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = shift_year_month(year, month, 1);
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}

pub fn active_cycle_for_date(today: NaiveDate, reset_day: u32) -> BillingCycle {
    let rd = reset_day.clamp(1, 28);
    if rd == 1 {
        let y = today.year();
        let m = today.month();
        let start = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today);
        let end = NaiveDate::from_ymd_opt(y, m, last_day_of_month(y, m)).unwrap_or(today);
        let key = format!("{y:04}-{m:02}");
        return BillingCycle {
            key: key.clone(),
            label: key.clone(),
            start_date: start,
            end_date: end,
            ledger_months: vec![key],
        };
    }

    let (sy, sm) = if today.day() >= rd {
        (today.year(), today.month())
    } else {
        shift_year_month(today.year(), today.month(), -1)
    };
    let (ey, em) = shift_year_month(sy, sm, 1);
    let start = NaiveDate::from_ymd_opt(sy, sm, rd).unwrap_or(today);
    let end = NaiveDate::from_ymd_opt(ey, em, rd - 1).unwrap_or(today);
    let key = start.format("%Y-%m-%d").to_string();
    let label = format!("{} – {}", start.format("%b %-d"), end.format("%b %-d"));
    let ledger_months = vec![format!("{sy:04}-{sm:02}"), format!("{ey:04}-{em:02}")];
    BillingCycle {
        key,
        label,
        start_date: start,
        end_date: end,
        ledger_months,
    }
}

pub fn list_available_cycles(dir: &Path, reset_day: u32, today: NaiveDate) -> Vec<BillingCycle> {
    let rd = reset_day.clamp(1, 28);
    let mut by_key: BTreeMap<String, BillingCycle> = BTreeMap::new();
    let active = active_cycle_for_date(today, rd);
    by_key.insert(active.key.clone(), active);

    for m_key in list_available_months(dir) {
        if let Ok(d1) = NaiveDate::parse_from_str(&format!("{m_key}-01"), "%Y-%m-%d") {
            let c1 = active_cycle_for_date(d1, rd);
            by_key.entry(c1.key.clone()).or_insert(c1);
            if rd > 1 {
                if let Some(d2) = NaiveDate::from_ymd_opt(d1.year(), d1.month(), rd) {
                    let c2 = active_cycle_for_date(d2, rd);
                    by_key.entry(c2.key.clone()).or_insert(c2);
                }
            }
        }
    }

    let mut cycles: Vec<BillingCycle> = by_key.into_values().collect();
    cycles.sort_by(|a, b| b.start_date.cmp(&a.start_date));
    cycles
}

pub fn load_monthly_sub_usd(dir: &Path) -> f64 {
    let path = config_path(dir);
    let Ok(raw) = fs::read_to_string(path) else {
        return 200.0;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return 200.0;
    };
    val.get("monthlySubUsd")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(200.0)
}

fn write_config_field(dir: &Path, key: &str, value: Value) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Failed to create tracker dir: {e}"))?;
    let path = config_path(dir);
    let mut root = match fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
    {
        Some(Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    root.insert(key.to_string(), value);
    let serialized = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|e| format!("Failed to serialize config: {e}"))?;

    let tmp_name = format!(
        "config.{}.{}.tmp",
        std::process::id(),
        Local::now().timestamp_nanos_opt().unwrap_or(0)
    );
    let tmp_path = dir.join(tmp_name);
    fs::write(&tmp_path, serialized).map_err(|e| format!("Failed to write temp config: {e}"))?;

    if fs::rename(&tmp_path, &path).is_err() {
        let copy_res = fs::copy(&tmp_path, &path);
        let _ = fs::remove_file(&tmp_path);
        copy_res.map_err(|e| format!("Failed to update config.json: {e}"))?;
    }
    Ok(())
}

pub fn save_monthly_sub_usd(dir: &Path, amount: f64) -> Result<(), String> {
    if !amount.is_finite() || amount <= 0.0 || amount > 100_000.0 {
        return Err("Budget must be between $1 and $100,000.".to_string());
    }
    let rounded = (amount * 100.0).round() / 100.0;
    write_config_field(dir, "monthlySubUsd", Value::from(rounded))
}

pub fn save_billing_reset_day(dir: &Path, reset_day: u32) -> Result<(), String> {
    if !(1..=28).contains(&reset_day) {
        return Err("Billing reset day must be between 1 and 28.".to_string());
    }
    write_config_field(dir, "billingResetDay", Value::from(reset_day))
}

fn parse_local_dt(iso: &str) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|dt| dt.with_timezone(&Local))
}

fn parse_local_parts(iso: &str) -> (String, Option<u32>, Option<u32>) {
    if let Some(local) = parse_local_dt(iso) {
        return (
            local.format("%Y-%m-%d").to_string(),
            Some(local.hour()),
            Some(local.day()),
        );
    }
    let date = iso.get(0..10).unwrap_or("").to_string();
    let day = date
        .get(8..10)
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&d| (1..=31).contains(&d));
    (date, None, day)
}

pub fn format_time_label(iso: &str, show_date: bool) -> String {
    if iso.is_empty() {
        return "—".to_string();
    }
    if let Some(local) = parse_local_dt(iso) {
        if show_date {
            return local.format("%b %-d").to_string();
        }
        return local.format("%-I:%M %p").to_string();
    }
    "—".to_string()
}

pub fn format_hour_short(hour: u32) -> String {
    match hour % 24 {
        0 => "12a".to_string(),
        1..=11 => format!("{}a", hour % 24),
        12 => "12p".to_string(),
        h => format!("{}p", h - 12),
    }
}

pub fn format_hour_range(hour: u32) -> String {
    let h = hour % 24;
    let next = (h + 1) % 24;
    let fmt = |x: u32| match x {
        0 => "12:00 AM".to_string(),
        1..=11 => format!("{x}:00 AM"),
        12 => "12:00 PM".to_string(),
        v => format!("{}:00 PM", v - 12),
    };
    format!("{} – {}", fmt(h), fmt(next))
}

pub fn format_tokens(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 100_000 {
        format!("{:.0}k", n as f64 / 1_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn format_usd(amount: f64) -> String {
    let val = if amount.is_finite() {
        amount.max(0.0)
    } else {
        0.0
    };
    let rounded = format!("{val:.2}");
    let mut parts = rounded.split('.');
    let int_part = parts.next().unwrap_or("0");
    let frac_part = parts.next().unwrap_or("00");
    let mut with_commas = String::with_capacity(int_part.len() + 4);
    for (idx, ch) in int_part.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            with_commas.push(',');
        }
        with_commas.push(ch);
    }
    let formatted_int: String = with_commas.chars().rev().collect();
    format!("${formatted_int}.{frac_part}")
}

#[allow(dead_code)]
pub fn format_usd_compact(amount: f64) -> String {
    let val = if amount.is_finite() {
        amount.max(0.0)
    } else {
        0.0
    };
    if val >= 1_000.0 {
        format!("${:.1}k", val / 1_000.0)
    } else if val >= 10.0 {
        format!("${:.0}", val)
    } else if val >= 1.0 {
        format!("${:.1}", val)
    } else if val > 0.0 {
        format!("${:.2}", val)
    } else {
        "$0".to_string()
    }
}

pub fn short_model(model: &str) -> String {
    let trimmed = model.trim().trim_start_matches("models/");
    if trimmed.is_empty() || trimmed == "unknown" {
        "Unknown".to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_model_key(model: &str) -> String {
    let trimmed = model.trim();
    let stripped = trimmed
        .strip_prefix("models/")
        .or_else(|| trimmed.strip_prefix("MODELS/"))
        .unwrap_or(trimmed);
    stripped.to_ascii_lowercase()
}

fn extract_effort_label(key: &str) -> Option<&'static str> {
    if key.ends_with("-xhigh") || key.ends_with("_xhigh") {
        Some("XHigh")
    } else if key.ends_with("-high") || key.ends_with("_high") {
        Some("High")
    } else if key.ends_with("-medium") || key.ends_with("_medium") || key.ends_with("-med") {
        Some("Medium")
    } else if key.ends_with("-low") || key.ends_with("_low") {
        Some("Low")
    } else if key.ends_with("-minimal") || key.ends_with("-min") {
        Some("Minimal")
    } else {
        None
    }
}

fn title_case_model(key: &str) -> String {
    key.split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn model_family_normalized(key: &str) -> &'static str {
    if key.is_empty() || key == "unknown" {
        return "Other";
    }
    if key.contains("neon") {
        "Gemini Neon"
    } else if key.contains("hydrogen") {
        "Gemini Hydrogen"
    } else if key.contains("carbon") {
        "Gemini Carbon"
    } else if key.contains("helium") {
        "Gemini Helium"
    } else if key.contains("flash") && key.contains("lit") {
        "Flash Lite"
    } else if key.contains("flash") {
        "Gemini Flash"
    } else if key.contains("claude") {
        "Claude"
    } else {
        "Other"
    }
}

pub fn model_family(model: &str) -> &'static str {
    let key = normalize_model_key(model);
    model_family_normalized(&key)
}

pub fn display_model_name(model: &str) -> String {
    let key = normalize_model_key(model);
    if key.is_empty() || key == "unknown" {
        return "Unknown".to_string();
    }
    let family = model_family_normalized(&key);
    match family {
        "Gemini Neon" | "Gemini Hydrogen" | "Gemini Carbon" | "Gemini Helium" | "Gemini Flash" => {
            if let Some(effort) = extract_effort_label(&key) {
                format!("{family} ({effort})")
            } else {
                family.to_string()
            }
        }
        "Flash Lite" => "Flash Lite".to_string(),
        _ => {
            let titled = title_case_model(&key);
            if titled.is_empty() {
                "Unknown".to_string()
            } else {
                titled
            }
        }
    }
}

#[allow(dead_code)]
pub fn nice_axis_max(raw_max: f64) -> f64 {
    if !raw_max.is_finite() || raw_max <= 0.0 {
        return 1.0;
    }
    let exp = raw_max.log10().floor();
    let base = 10f64.powf(exp);
    let frac = raw_max / base;
    let nice = if frac <= 1.0 {
        1.0
    } else if frac <= 1.5 {
        1.5
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 2.5 {
        2.5
    } else if frac <= 3.0 {
        3.0
    } else if frac <= 4.0 {
        4.0
    } else if frac <= 5.0 {
        5.0
    } else if frac <= 6.0 {
        6.0
    } else if frac <= 8.0 {
        8.0
    } else {
        10.0
    };
    nice * base
}

fn compute_model_stats(rows: &[ChatRow], grand_total_usd: f64) -> Vec<ModelStat> {
    struct Acc {
        own_usd: f64,
        subagent_usd: f64,
        input_tokens: u64,
        output_tokens: u64,
        threads: usize,
    }
    let mut map: HashMap<String, Acc> = HashMap::new();

    for row in rows {
        let model_name = short_model(&row.model);
        let entry = map.entry(model_name).or_insert(Acc {
            own_usd: 0.0,
            subagent_usd: 0.0,
            input_tokens: 0,
            output_tokens: 0,
            threads: 0,
        });
        entry.own_usd += row.own_usd;
        entry.input_tokens = entry.input_tokens.saturating_add(row.own_input_tokens);
        entry.output_tokens = entry.output_tokens.saturating_add(row.own_output_tokens);
        entry.threads += 1;

        for sub in &row.subagents {
            let sub_model = short_model(&sub.model);
            let sub_entry = map.entry(sub_model).or_insert(Acc {
                own_usd: 0.0,
                subagent_usd: 0.0,
                input_tokens: 0,
                output_tokens: 0,
                threads: 0,
            });
            sub_entry.subagent_usd += sub.total_usd;
            sub_entry.input_tokens = sub_entry.input_tokens.saturating_add(sub.input_tokens);
            sub_entry.output_tokens = sub_entry.output_tokens.saturating_add(sub.output_tokens);
            sub_entry.threads += 1;
        }
    }

    let denom = if grand_total_usd > 0.0 {
        grand_total_usd
    } else {
        map.values().map(|a| a.own_usd + a.subagent_usd).sum::<f64>()
    };

    let mut stats: Vec<ModelStat> = map
        .into_iter()
        .map(|(model, acc)| {
            let total_usd = acc.own_usd + acc.subagent_usd;
            let total_tokens = acc.input_tokens.saturating_add(acc.output_tokens);
            let share_pct = if denom > 0.0 {
                (total_usd / denom) * 100.0
            } else {
                0.0
            };
            let usd_per_1m = if total_tokens > 0 {
                total_usd / (total_tokens as f64 / 1_000_000.0)
            } else {
                0.0
            };
            ModelStat {
                model,
                total_usd,
                own_usd: acc.own_usd,
                subagent_usd: acc.subagent_usd,
                input_tokens: acc.input_tokens,
                output_tokens: acc.output_tokens,
                total_tokens,
                threads: acc.threads,
                share_pct,
                usd_per_1m,
            }
        })
        .collect();

    stats.sort_by(|a, b| {
        b.total_usd
            .partial_cmp(&a.total_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.total_tokens.cmp(&a.total_tokens))
            .then_with(|| a.model.cmp(&b.model))
    });
    stats
}

#[derive(Default)]
struct BucketAcc {
    own_usd: f64,
    subagent_usd: f64,
    total_tokens: u64,
    events: usize,
}

fn compute_time_buckets(rows: &[ChatRow]) -> (Vec<TimeBucket>, Vec<TimeBucket>, bool) {
    let mut distinct_days: BTreeMap<String, BucketAcc> = BTreeMap::new();
    let mut by_hour: [BucketAcc; 24] = std::array::from_fn(|_| BucketAcc::default());

    for row in rows {
        let parent_dt = parse_local_dt(&row.updated_at);
        let parent_day = parent_dt
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| row.date_local.clone());
        let parent_hour = parent_dt.map(|d| d.hour() as usize).unwrap_or(12);

        let own_tokens = row.own_input_tokens.saturating_add(row.own_output_tokens);

        if !parent_day.is_empty() {
            let d_acc = distinct_days.entry(parent_day.clone()).or_default();
            d_acc.own_usd += row.own_usd;
            d_acc.total_tokens = d_acc.total_tokens.saturating_add(own_tokens);
            d_acc.events += 1;
        }
        let h_acc = &mut by_hour[parent_hour];
        h_acc.own_usd += row.own_usd;
        h_acc.total_tokens = h_acc.total_tokens.saturating_add(own_tokens);
        h_acc.events += 1;

        for sub in &row.subagents {
            let sub_dt = parse_local_dt(&sub.updated_at);
            let sub_day = sub_dt
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| parent_day.clone());
            // Keep subagents attributed to the parent's day if they crossed midnight so daily totals stay consistent with scope filtering
            let effective_day = if sub_day == parent_day || parent_day.is_empty() {
                sub_day.clone()
            } else {
                parent_day.clone()
            };
            let effective_hour = match sub_dt {
                Some(dt) if sub_day == parent_day => dt.hour() as usize,
                _ => parent_hour,
            };

            if !effective_day.is_empty() {
                let d_acc = distinct_days.entry(effective_day).or_default();
                d_acc.subagent_usd += sub.total_usd;
                d_acc.total_tokens = d_acc.total_tokens.saturating_add(sub.total_tokens);
                d_acc.events += 1;
            }
            let sh_acc = &mut by_hour[effective_hour];
            sh_acc.subagent_usd += sub.total_usd;
            sh_acc.total_tokens = sh_acc.total_tokens.saturating_add(sub.total_tokens);
            sh_acc.events += 1;
        }
    }

    let multi_day = distinct_days.len() > 1;

    // Build contiguous hourly buckets across active hours
    let active_hours: Vec<usize> = (0..24)
        .filter(|&h| by_hour[h].events > 0 || by_hour[h].own_usd + by_hour[h].subagent_usd > 0.0)
        .collect();

    let mut hourly_buckets = Vec::new();
    if let (Some(&first_h), Some(&last_h)) = (active_hours.first(), active_hours.last()) {
        // Ensure a pleasing span of at least 4 hours when only 1-2 hours are active
        let start_h = first_h.saturating_sub(if last_h - first_h < 3 { 1 } else { 0 });
        let end_h = (last_h + if last_h - start_h < 3 { 1 } else { 0 }).min(23);
        let mut cum_usd = 0.0;
        let mut cum_tok = 0u64;
        for h in start_h..=end_h {
            let acc = &by_hour[h];
            let total_usd = acc.own_usd + acc.subagent_usd;
            cum_usd += total_usd;
            cum_tok = cum_tok.saturating_add(acc.total_tokens);
            hourly_buckets.push(TimeBucket {
                label: format_hour_short(h as u32),
                detail_label: if multi_day {
                    format!("{} (all days)", format_hour_range(h as u32))
                } else {
                    format_hour_range(h as u32)
                },
                own_usd: acc.own_usd,
                subagent_usd: acc.subagent_usd,
                total_usd,
                cumulative_usd: cum_usd,
                total_tokens: acc.total_tokens,
                cumulative_tokens: cum_tok,
                events: acc.events,
            });
        }
    }

    // Build contiguous daily buckets if dates parse cleanly
    let mut daily_buckets = Vec::new();
    if !distinct_days.is_empty() {
        let keys: Vec<String> = distinct_days.keys().cloned().collect();
        let parsed_start = keys
            .first()
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
        let parsed_end = keys
            .last()
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());

        let mut cum_usd = 0.0;
        let mut cum_tok = 0u64;

        if let (Some(start), Some(end)) = (parsed_start, parsed_end) {
            let span_days = (end - start).num_days();
            if span_days >= 0 && span_days <= 35 {
                let mut cur = start;
                while cur <= end {
                    let key = cur.format("%Y-%m-%d").to_string();
                    let acc = distinct_days.get(&key);
                    let own_usd = acc.map(|a| a.own_usd).unwrap_or(0.0);
                    let subagent_usd = acc.map(|a| a.subagent_usd).unwrap_or(0.0);
                    let total_usd = own_usd + subagent_usd;
                    let total_tokens = acc.map(|a| a.total_tokens).unwrap_or(0);
                    let events = acc.map(|a| a.events).unwrap_or(0);
                    cum_usd += total_usd;
                    cum_tok = cum_tok.saturating_add(total_tokens);
                    daily_buckets.push(TimeBucket {
                        label: cur.format("%b %-d").to_string(),
                        detail_label: cur.format("%a, %b %-d, %Y").to_string(),
                        own_usd,
                        subagent_usd,
                        total_usd,
                        cumulative_usd: cum_usd,
                        total_tokens,
                        cumulative_tokens: cum_tok,
                        events,
                    });
                    if let Some(next) = cur.succ_opt() {
                        cur = next;
                    } else {
                        break;
                    }
                }
            } else {
                for (key, acc) in &distinct_days {
                    let total_usd = acc.own_usd + acc.subagent_usd;
                    cum_usd += total_usd;
                    cum_tok = cum_tok.saturating_add(acc.total_tokens);
                    let label = NaiveDate::parse_from_str(key, "%Y-%m-%d")
                        .map(|d| d.format("%b %-d").to_string())
                        .unwrap_or_else(|_| key.clone());
                    daily_buckets.push(TimeBucket {
                        label: label.clone(),
                        detail_label: key.clone(),
                        own_usd: acc.own_usd,
                        subagent_usd: acc.subagent_usd,
                        total_usd,
                        cumulative_usd: cum_usd,
                        total_tokens: acc.total_tokens,
                        cumulative_tokens: cum_tok,
                        events: acc.events,
                    });
                }
            }
        }
    }

    (hourly_buckets, daily_buckets, multi_day)
}

pub fn load_dashboard(dir: &Path, requested_period: Option<&str>, scope: Scope) -> DashboardData {
    let available_months = list_available_months(dir);
    let billing_reset_day = load_billing_reset_day(dir);
    let today_date = Local::now().date_naive();
    let local_today = today_date.format("%Y-%m-%d").to_string();
    let mut cycles = list_available_cycles(dir, billing_reset_day, today_date);

    let active_cycle = active_cycle_for_date(today_date, billing_reset_day);
    let selected_cycle = match requested_period {
        Some(req) => {
            if let Some(found) = cycles.iter().find(|c| c.key == req) {
                found.clone()
            } else if is_valid_month(req) {
                if let Ok(d) = NaiveDate::parse_from_str(
                    &format!("{req}-{:02}", billing_reset_day.clamp(1, 28)),
                    "%Y-%m-%d",
                ) {
                    active_cycle_for_date(d, billing_reset_day)
                } else {
                    active_cycle.clone()
                }
            } else if let Ok(d) = NaiveDate::parse_from_str(req, "%Y-%m-%d") {
                active_cycle_for_date(d, billing_reset_day)
            } else {
                active_cycle.clone()
            }
        }
        None => active_cycle.clone(),
    };
    if !cycles.iter().any(|c| c.key == selected_cycle.key) {
        cycles.push(selected_cycle.clone());
        cycles.sort_by(|a, b| b.start_date.cmp(&a.start_date));
    }
    let available_period_labels: Vec<(String, String)> = cycles
        .iter()
        .map(|c| (c.key.clone(), c.label.clone()))
        .collect();

    let monthly_sub_usd = load_monthly_sub_usd(dir).max(0.01);
    let c_path = config_path(dir);
    let c_mtime = file_mtime(&c_path);

    let mut ledger_mtimes = Vec::with_capacity(selected_cycle.ledger_months.len());
    let mut merged_convs: HashMap<String, ConversationEntry> = HashMap::new();
    let mut latest_updated_at: Option<String> = None;

    for m_key in &selected_cycle.ledger_months {
        let l_path = ledger_path(dir, m_key);
        ledger_mtimes.push(file_mtime(&l_path));
        let ledger: LedgerFile = fs::read_to_string(&l_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if let Some(ts) = ledger.updated_at {
            if latest_updated_at.as_ref().is_none_or(|cur| ts > *cur) {
                latest_updated_at = Some(ts);
            }
        }
        for (cid, entry) in ledger.conversations {
            let key = if entry.conversation_id.is_empty() {
                cid
            } else {
                entry.conversation_id.clone()
            };
            let replace = match merged_convs.get(&key) {
                None => true,
                Some(prev) => {
                    let prev_tok = prev
                        .total_tokens
                        .unwrap_or_else(|| prev.input_tokens.saturating_add(prev.output_tokens));
                    let next_tok = entry
                        .total_tokens
                        .unwrap_or_else(|| entry.input_tokens.saturating_add(entry.output_tokens));
                    next_tok > prev_tok
                        || (next_tok == prev_tok && entry.updated_at > prev.updated_at)
                }
            };
            if replace {
                merged_convs.insert(key, entry);
            }
        }
    }

    let first_mtime = ledger_mtimes.first().copied().flatten();

    let mut all_rows: Vec<ChatRow> = merged_convs
        .into_iter()
        .filter_map(|(key, entry)| {
            let id = if entry.conversation_id.is_empty() {
                key
            } else {
                entry.conversation_id
            };
            let first_seen_at = if entry.first_seen_at.is_empty() {
                entry.updated_at.clone()
            } else {
                entry.first_seen_at.clone()
            };
            let updated_at = if entry.updated_at.is_empty() {
                entry.first_seen_at
            } else {
                entry.updated_at
            };
            let (date_local, hour_local, day_local) = parse_local_parts(&updated_at);
            if let Ok(d) = NaiveDate::parse_from_str(&date_local, "%Y-%m-%d") {
                if d < selected_cycle.start_date || d > selected_cycle.end_date {
                    return None;
                }
            }

            let mut subagents: Vec<SubagentRow> = entry
                .subagents
                .into_iter()
                .map(|(sub_id, s)| SubagentRow {
                    id: sub_id,
                    model: if s.model.is_empty() {
                        "unknown".to_string()
                    } else {
                        s.model
                    },
                    input_tokens: s.input_tokens,
                    cache_read_tokens: s.cache_read_tokens,
                    output_tokens: s.output_tokens,
                    total_tokens: s.input_tokens.saturating_add(s.output_tokens),
                    total_usd: if s.total_usd.is_finite() {
                        s.total_usd.max(0.0)
                    } else {
                        0.0
                    },
                    updated_at: s.updated_at,
                })
                .collect();
            subagents.sort_by(|a, b| {
                b.total_usd
                    .partial_cmp(&a.total_usd)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.total_tokens.cmp(&a.total_tokens))
            });

            let sub_in_sum: u64 = subagents.iter().map(|s| s.input_tokens).sum();
            let sub_out_sum: u64 = subagents.iter().map(|s| s.output_tokens).sum();
            let own_input_tokens = entry
                .own_input_tokens
                .unwrap_or_else(|| entry.input_tokens.saturating_sub(sub_in_sum));
            let own_output_tokens = entry
                .own_output_tokens
                .unwrap_or_else(|| entry.output_tokens.saturating_sub(sub_out_sum));

            let total_tokens = entry
                .total_tokens
                .unwrap_or_else(|| entry.input_tokens.saturating_add(entry.output_tokens));
            let total_usd = if entry.total_usd.is_finite() {
                entry.total_usd.max(0.0)
            } else {
                0.0
            };
            let subagent_usd = if entry.subagent_usd.is_finite() {
                entry.subagent_usd.max(0.0)
            } else {
                0.0
            };
            let own_usd = entry
                .own_usd
                .filter(|v| v.is_finite())
                .map(|v| v.max(0.0))
                .unwrap_or_else(|| (total_usd - subagent_usd).max(0.0));
            let model = if entry.model.is_empty() {
                "unknown".to_string()
            } else {
                entry.model
            };
            let family = model_family(&model).to_string();
            let title = {
                let normalized = entry.title.split_whitespace().collect::<Vec<_>>().join(" ");
                if normalized.is_empty() {
                    id.chars().take(12).collect()
                } else {
                    normalized
                }
            };

            Some(ChatRow {
                id,
                title,
                model,
                model_family: family,
                source_exact: entry.source == "cli_exact" || entry.source == "app_exact",
                first_seen_at,
                updated_at,
                date_local,
                hour_local,
                day_local,
                own_input_tokens,
                own_output_tokens,
                input_tokens: entry.input_tokens,
                cache_read_tokens: entry.cache_read_tokens,
                output_tokens: entry.output_tokens,
                total_tokens,
                own_usd,
                subagent_usd,
                total_usd,
                subagents,
            })
        })
        .collect();

    all_rows.sort_by(|a, b| {
        b.total_usd
            .partial_cmp(&a.total_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });

    let month_count = all_rows.len();
    let month_total_usd: f64 = all_rows.iter().map(|r| r.total_usd).sum();
    let today_count = all_rows
        .iter()
        .filter(|r| r.date_local == local_today)
        .count();

    let rows: Vec<ChatRow> = match scope {
        Scope::Today => all_rows
            .into_iter()
            .filter(|r| r.date_local == local_today)
            .collect(),
        Scope::Month => all_rows,
    };

    let total_tokens: u64 = rows.iter().map(|r| r.total_tokens).sum();
    let input_tokens: u64 = rows.iter().map(|r| r.input_tokens).sum();
    let output_tokens: u64 = rows.iter().map(|r| r.output_tokens).sum();
    let total_usd: f64 = rows.iter().map(|r| r.total_usd).sum();
    let own_usd: f64 = rows.iter().map(|r| r.own_usd).sum();
    let subagent_usd: f64 = rows.iter().map(|r| r.subagent_usd).sum();
    let subagent_threads: usize = rows.iter().map(|r| r.subagents.len()).sum();

    let model_stats = compute_model_stats(&rows, total_usd);
    let (hourly_buckets, daily_buckets, hourly_is_multi_day) = compute_time_buckets(&rows);

    let peak_source = if daily_buckets.len() >= 3 && scope == Scope::Month {
        &daily_buckets
    } else {
        &hourly_buckets
    };
    let (peak_label, peak_usd) = peak_source
        .iter()
        .max_by(|a, b| {
            a.total_usd
                .partial_cmp(&b.total_usd)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .filter(|b| b.total_usd > 0.0)
        .map(|b| (b.label.clone(), b.total_usd))
        .unwrap_or_else(|| ("—".to_string(), 0.0));

    let avg_usd_per_chat = if !rows.is_empty() {
        total_usd / rows.len() as f64
    } else {
        0.0
    };
    let avg_usd_per_1m_tokens = if total_tokens > 0 {
        total_usd / (total_tokens as f64 / 1_000_000.0)
    } else {
        0.0
    };

    let summary = Summary {
        total_tokens,
        input_tokens,
        output_tokens,
        total_usd,
        own_usd,
        subagent_usd,
        monthly_sub_usd,
        value_multiple: total_usd / monthly_sub_usd,
        month_total_usd,
        month_value_multiple: month_total_usd / monthly_sub_usd,
        root_chats: rows.len(),
        subagent_threads,
        today_count,
        month_count,
        avg_usd_per_chat,
        avg_usd_per_1m_tokens,
        peak_label,
        peak_usd,
    };

    DashboardData {
        month: selected_cycle.key,
        period_label: selected_cycle.label,
        billing_reset_day,
        local_today,
        available_months,
        available_period_labels,
        ledger_months: selected_cycle.ledger_months,
        updated_at: latest_updated_at,
        summary,
        conversations: rows,
        model_stats,
        hourly_buckets,
        daily_buckets,
        hourly_is_multi_day,
        ledger_mtime: first_mtime,
        ledger_mtimes,
        config_mtime: c_mtime,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_formatting_and_axis() {
        assert_eq!(format_tokens(0), "0");
        assert_eq!(format_tokens(950), "950");
        assert_eq!(format_tokens(12_400), "12.4k");
        assert_eq!(format_tokens(345_600), "346k");
        assert_eq!(format_tokens(24_807_016), "24.81M");
        assert_eq!(format_usd(0.0), "$0.00");
        assert_eq!(format_usd(-5.0), "$0.00");
        assert_eq!(format_usd(f64::NAN), "$0.00");
        assert_eq!(format_usd(121.136), "$121.14");
        assert_eq!(format_usd(1234.5), "$1,234.50");
        assert_eq!(format_usd_compact(0.0), "$0");
        assert_eq!(format_usd_compact(0.45), "$0.45");
        assert_eq!(format_usd_compact(2.5), "$2.5");
        assert_eq!(format_usd_compact(27.7), "$28");
        assert_eq!(format_usd_compact(1500.0), "$1.5k");
        assert_eq!(nice_axis_max(0.0), 1.0);
        assert_eq!(nice_axis_max(27.72), 30.0);
        assert_eq!(nice_axis_max(123.15), 150.0);
        assert_eq!(format_hour_short(0), "12a");
        assert_eq!(format_hour_short(12), "12p");
        assert_eq!(format_hour_short(19), "7p");
    }

    #[test]
    fn test_empty_dir_safe() {
        let tmp = env::temp_dir().join(format!("agy_empty_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let data = load_dashboard(&tmp, None, Scope::Month);
        assert_eq!(data.conversations.len(), 0);
        assert_eq!(data.model_stats.len(), 0);
        assert_eq!(data.hourly_buckets.len(), 0);
        assert_eq!(data.daily_buckets.len(), 0);
        assert_eq!(data.summary.total_usd, 0.0);
        assert!(data.summary.avg_usd_per_chat.is_finite());
        assert!(data.summary.avg_usd_per_1m_tokens.is_finite());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_budget_validation_and_persistence() {
        let tmp = env::temp_dir().join(format!("agy_budget_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        assert!(save_monthly_sub_usd(&tmp, 0.0).is_err());
        assert!(save_monthly_sub_usd(&tmp, -10.0).is_err());
        assert!(save_monthly_sub_usd(&tmp, f64::NAN).is_err());
        assert!(save_monthly_sub_usd(&tmp, 100_001.0).is_err());
        assert!(save_monthly_sub_usd(&tmp, 150.25).is_ok());
        assert!((load_monthly_sub_usd(&tmp) - 150.25).abs() < 0.001);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_synthetic_analytics_reconciliation() {
        let tmp = env::temp_dir().join(format!("agy_synth_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let ledger = r#"{
          "version": 1,
          "month": "2026-12",
          "updatedAt": "2026-12-27T18:30:00Z",
          "conversations": {
            "c1": {
              "conversation_id": "c1",
              "title": "Alpha",
              "model": "gemini-4-neon-xhigh",
              "source": "app_estimated",
              "own_usd": 2.0,
              "own_input_tokens": 100000,
              "own_output_tokens": 20000,
              "input_tokens": 300000,
              "output_tokens": 50000,
              "total_tokens": 350000,
              "subagent_usd": 3.0,
              "total_usd": 5.0,
              "updated_at": "2026-12-27T16:15:00Z",
              "subagents": {
                "s1": {
                  "model": "gemini-helium-xhigh",
                  "input_tokens": 200000,
                  "output_tokens": 30000,
                  "total_usd": 3.0,
                  "updated_at": "2026-12-27T16:10:00Z"
                }
              }
            }
          }
        }"#;
        fs::write(tmp.join("ledger-2026-12.json"), ledger).unwrap();
        let data = load_dashboard(&tmp, Some("2026-12"), Scope::Month);
        assert_eq!(data.model_stats.len(), 2);
        let model_sum: f64 = data.model_stats.iter().map(|m| m.total_usd).sum();
        assert!((model_sum - 5.0).abs() < 1e-6);
        assert_eq!(data.model_stats[0].model, "gemini-helium-xhigh");
        assert!((data.model_stats[0].total_usd - 3.0).abs() < 1e-6);
        let hourly_sum: f64 = data.hourly_buckets.iter().map(|b| b.total_usd).sum();
        assert!((hourly_sum - 5.0).abs() < 1e-6);
        let daily_sum: f64 = data.daily_buckets.iter().map(|b| b.total_usd).sum();
        assert!((daily_sum - 5.0).abs() < 1e-6);
        assert!((data.hourly_buckets.last().unwrap().cumulative_usd - 5.0).abs() < 1e-6);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_load_live_ledger_reconciles() {
        let dir = tracker_dir();
        if !dir.exists() {
            return;
        }
        let data = load_dashboard(&dir, None, Scope::Month);
        assert!(!data.available_months.is_empty());
        assert!(data.summary.month_count > 0);
        assert!(data.summary.total_tokens > 0);
        assert!(data.summary.total_usd > 0.0);
        assert!(!data.model_stats.is_empty());
        assert!(!data.hourly_buckets.is_empty());
        let model_sum: f64 = data.model_stats.iter().map(|m| m.total_usd).sum();
        assert!(
            (model_sum - data.summary.total_usd).abs() < 0.05,
            "model sum {model_sum} vs total {}",
            data.summary.total_usd
        );
        let hourly_sum: f64 = data.hourly_buckets.iter().map(|b| b.total_usd).sum();
        assert!(
            (hourly_sum - data.summary.total_usd).abs() < 0.05,
            "hourly sum {hourly_sum} vs total {}",
            data.summary.total_usd
        );
    }

    #[test]
    fn test_display_model_name() {
        assert_eq!(
            display_model_name("gemini-4-neon-xhigh"),
            "Gemini Neon (XHigh)"
        );
        assert_eq!(
            display_model_name("gemini-4-neon-high"),
            "Gemini Neon (High)"
        );
        assert_eq!(
            display_model_name("gemini-4-neon-medium"),
            "Gemini Neon (Medium)"
        );
        assert_eq!(
            display_model_name("gemini-4-hydrogen-tiered-high"),
            "Gemini Hydrogen (High)"
        );
        assert_eq!(
            display_model_name("gemini-4-hydrogen-ti"),
            "Gemini Hydrogen"
        );
        assert_eq!(
            display_model_name("gemini-4-carbon-high"),
            "Gemini Carbon (High)"
        );
        assert_eq!(
            display_model_name("gemini-helium-xhigh"),
            "Gemini Helium (XHigh)"
        );
        assert_eq!(
            display_model_name("gemini-helium-tiered-xhigh"),
            "Gemini Helium (XHigh)"
        );
        assert_eq!(display_model_name("gemini-3.5-flash-lite"), "Flash Lite");
        assert_eq!(display_model_name("gemini-3.5-flash-lit"), "Flash Lite");
        assert_eq!(display_model_name("claude-opus-5.5"), "Claude Opus 5.5");
        assert_eq!(display_model_name("claude-sonnet-5.5"), "Claude Sonnet 5.5");
        assert_eq!(
            display_model_name("models/gemini-4-neon-xhigh"),
            "Gemini Neon (XHigh)"
        );
        assert_eq!(display_model_name("unknown"), "Unknown");
        assert_eq!(display_model_name(""), "Unknown");
        assert_eq!(display_model_name("custom-model-v2"), "Custom Model V2");
    }

    #[test]
    fn test_model_family() {
        assert_eq!(model_family("gemini-4-neon-xhigh"), "Gemini Neon");
        assert_eq!(model_family("gemini-4-neon-medium"), "Gemini Neon");
        assert_eq!(
            model_family("gemini-4-hydrogen-tiered-high"),
            "Gemini Hydrogen"
        );
        assert_eq!(model_family("gemini-4-hydrogen-ti"), "Gemini Hydrogen");
        assert_eq!(model_family("gemini-4-carbon-high"), "Gemini Carbon");
        assert_eq!(model_family("gemini-helium-xhigh"), "Gemini Helium");
        assert_eq!(
            model_family("gemini-helium-tiered-xhigh"),
            "Gemini Helium"
        );
        assert_eq!(model_family("gemini-3.5-flash-lite"), "Flash Lite");
        assert_eq!(model_family("gemini-3.5-flash-lit"), "Flash Lite");
        assert_eq!(model_family("claude-opus-5.5"), "Claude");
        assert_eq!(model_family("claude-sonnet-5.5"), "Claude");
        assert_eq!(model_family("models/gemini-4-neon-high"), "Gemini Neon");
        assert_eq!(model_family("unknown"), "Other");
        assert_eq!(model_family(""), "Other");
        assert_eq!(model_family("some-other-model"), "Other");
    }

    #[test]
    fn test_hour_and_day_local_parsing() {
        let iso = "2026-12-27T16:15:00Z";
        let expected_local = DateTime::parse_from_rfc3339(iso)
            .unwrap()
            .with_timezone(&Local);
        let (date, hour, day) = parse_local_parts(iso);
        assert_eq!(date, expected_local.format("%Y-%m-%d").to_string());
        assert_eq!(hour, Some(expected_local.hour()));
        assert_eq!(day, Some(expected_local.day()));

        // Date-only fallback yields day without hour
        let (d2, h2, day2) = parse_local_parts("2026-12-27");
        assert_eq!(d2, "2026-12-27");
        assert_eq!(h2, None);
        assert_eq!(day2, Some(27));

        // Empty / invalid inputs stay safe
        let (d3, h3, day3) = parse_local_parts("");
        assert_eq!(d3, "");
        assert_eq!(h3, None);
        assert_eq!(day3, None);

        let (_, h4, day4) = parse_local_parts("not-a-timestamp");
        assert_eq!(h4, None);
        assert_eq!(day4, None);

        // Verify load_dashboard populates new ChatRow and SubagentRow fields
        let tmp = env::temp_dir().join(format!("agy_fields_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let ledger = r#"{
          "version": 1,
          "month": "2026-12",
          "updatedAt": "2026-12-27T18:30:00Z",
          "conversations": {
            "c1": {
              "conversation_id": "c1",
              "title": "Beta",
              "model": "gemini-4-neon-xhigh",
              "source": "cli_exact",
              "first_seen_at": "2026-12-27T15:00:00Z",
              "updated_at": "2026-12-27T16:15:00Z",
              "input_tokens": 2500,
              "output_tokens": 500,
              "total_usd": 1.25,
              "subagent_usd": 0.25,
              "subagents": {
                "s1": {
                  "model": "gemini-4-hydrogen-tiered-high",
                  "input_tokens": 1000,
                  "output_tokens": 200,
                  "total_usd": 0.25,
                  "updated_at": "2026-12-27T16:10:00Z"
                }
              }
            }
          }
        }"#;
        fs::write(tmp.join("ledger-2026-12.json"), ledger).unwrap();
        let data = load_dashboard(&tmp, Some("2026-12"), Scope::Month);
        assert_eq!(data.conversations.len(), 1);
        let row = &data.conversations[0];
        assert_eq!(row.first_seen_at, "2026-12-27T15:00:00Z");
        assert_eq!(row.hour_local, Some(expected_local.hour()));
        assert_eq!(row.day_local, Some(expected_local.day()));
        assert_eq!(row.model_family, "Gemini Neon");
        assert_eq!(row.subagents.len(), 1);
        assert_eq!(row.subagents[0].input_tokens, 1000);
        assert_eq!(row.subagents[0].output_tokens, 200);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_billing_cycle_and_app_exact() {
        let dec14 = NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
        let c_dec14 = active_cycle_for_date(dec14, 15);
        assert_eq!(c_dec14.key, "2026-11-15");
        assert_eq!(c_dec14.label, "Nov 15 – Dec 14");
        assert_eq!(c_dec14.ledger_months, vec!["2026-11", "2026-12"]);

        let dec15 = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let c_dec15 = active_cycle_for_date(dec15, 15);
        assert_eq!(c_dec15.key, "2026-12-15");
        assert_eq!(c_dec15.label, "Dec 15 – Jan 14");
        assert_eq!(c_dec15.ledger_months, vec!["2026-12", "2027-01"]);

        let jan5 = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        let c_jan5 = active_cycle_for_date(jan5, 15);
        assert_eq!(c_jan5.key, "2026-12-15");
        assert_eq!(c_jan5.label, "Dec 15 – Jan 14");

        assert_eq!(format_tokens(8_843_241_344), "8.84B");
    }

    #[test]
    fn test_billing_reset_day_validation_and_persistence() {
        let tmp = env::temp_dir().join(format!("agy_reset_day_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let initial = r#"{"monthlySubUsd": 200, "showInlineAppRecap": true, "pricingPer1M": {"default": {"input": 3.0}}}"#;
        fs::write(config_path(&tmp), initial).unwrap();

        assert!(save_billing_reset_day(&tmp, 0).is_err());
        assert!(save_billing_reset_day(&tmp, 29).is_err());
        assert!(save_billing_reset_day(&tmp, 31).is_err());

        assert!(save_billing_reset_day(&tmp, 15).is_ok());
        assert_eq!(load_billing_reset_day(&tmp), 15);
        assert!((load_monthly_sub_usd(&tmp) - 200.0).abs() < 0.001);

        let raw = fs::read_to_string(config_path(&tmp)).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.get("showInlineAppRecap").and_then(|v| v.as_bool()), Some(true));
        assert!(parsed.get("pricingPer1M").is_some());

        assert!(save_billing_reset_day(&tmp, 1).is_ok());
        assert_eq!(load_billing_reset_day(&tmp), 1);
        assert!(save_billing_reset_day(&tmp, 28).is_ok());
        assert_eq!(load_billing_reset_day(&tmp), 28);
        let _ = fs::remove_dir_all(&tmp);
    }
}
