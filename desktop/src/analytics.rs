use crate::data::{
    display_model_name, format_hour_range, format_hour_short, model_family, ChatRow, DashboardData,
    Scope,
};
use chrono::NaiveDate;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

const TOP_CHAT_LIMIT: usize = 7;
const MIN_HOURLY_BUCKETS: usize = 6;
const DEFAULT_MONTHLY_SUB_USD: f64 = 200.0;
const MAX_FILLED_DAY_SPAN: i64 = 35;

#[derive(Debug, Clone)]
pub struct TimelineBucket {
    pub label: String,
    pub tooltip_title: String,
    pub usd: f64,
    pub tokens: u64,
    pub chat_count: usize,
}

#[derive(Debug, Clone)]
pub struct ModelSlice {
    pub name: String,
    pub usd: f64,
    pub tokens: u64,
    pub share_pct: f32,
    pub token_share_pct: f32,
    pub chat_count: usize,
    pub color_idx: usize,
}

#[derive(Debug, Clone)]
pub struct TopChatBar {
    pub id: String,
    pub title: String,
    pub model_label: String,
    pub own_usd: f64,
    pub subagent_usd: f64,
    pub total_usd: f64,
    pub total_tokens: u64,
}

#[derive(Debug, Clone, Default)]
pub struct IoSplit {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub input_pct: f32,
    pub output_pct: f32,
}

#[derive(Debug, Clone, Default)]
pub struct AgentSplit {
    pub own_usd: f64,
    pub subagent_usd: f64,
    pub own_pct: f32,
    pub subagent_pct: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PaceStats {
    pub monthly_sub_usd: f64,
    pub scope_usd: f64,
    pub month_usd: f64,
    pub scope_multiple: f64,
    pub month_multiple: f64,
    pub remaining_to_even_usd: f64,
}

#[derive(Debug, Clone, Default)]
pub struct AnalyticsSnapshot {
    pub timeline: Vec<TimelineBucket>,
    pub models: Vec<ModelSlice>,
    pub top_chats: Vec<TopChatBar>,
    pub io_split: IoSplit,
    pub agent_split: AgentSplit,
    pub pace: PaceStats,
    pub median_chat_usd: f64,
    pub avg_chat_usd: f64,
}

impl AnalyticsSnapshot {
    pub fn from_dashboard(data: &DashboardData, scope: Scope) -> Self {
        let rows: Vec<&ChatRow> = match scope {
            Scope::Today if !data.local_today.is_empty() => data
                .conversations
                .iter()
                .filter(|c| c.date_local == data.local_today)
                .collect(),
            _ => data.conversations.iter().collect(),
        };

        let scope_usd: f64 = rows.iter().map(|r| sanitize_nonneg(r.total_usd)).sum();
        let own_usd: f64 = rows.iter().map(|r| sanitize_nonneg(r.own_usd)).sum();
        let subagent_usd: f64 = rows.iter().map(|r| sanitize_nonneg(r.subagent_usd)).sum();

        let input_tokens: u64 = rows.iter().map(|r| r.input_tokens).sum();
        let output_tokens: u64 = rows.iter().map(|r| r.output_tokens).sum();
        let total_io = input_tokens.saturating_add(output_tokens);
        let (input_pct, output_pct) = if total_io > 0 {
            let denom = total_io as f64;
            (
                (input_tokens as f64 / denom * 100.0) as f32,
                (output_tokens as f64 / denom * 100.0) as f32,
            )
        } else {
            (0.0_f32, 0.0_f32)
        };

        let agent_total = own_usd + subagent_usd;
        let (own_pct, subagent_pct) = if agent_total > 0.0 {
            (
                (own_usd / agent_total * 100.0) as f32,
                (subagent_usd / agent_total * 100.0) as f32,
            )
        } else {
            (0.0_f32, 0.0_f32)
        };

        let monthly_sub_usd = if data.summary.monthly_sub_usd.is_finite()
            && data.summary.monthly_sub_usd > 0.0
        {
            data.summary.monthly_sub_usd
        } else {
            DEFAULT_MONTHLY_SUB_USD
        };
        let month_usd = sanitize_nonneg(data.summary.month_total_usd).max(scope_usd);
        let pace = PaceStats {
            monthly_sub_usd,
            scope_usd,
            month_usd,
            scope_multiple: scope_usd / monthly_sub_usd,
            month_multiple: month_usd / monthly_sub_usd,
            remaining_to_even_usd: (monthly_sub_usd - month_usd).max(0.0),
        };

        let avg_chat_usd = if rows.is_empty() {
            0.0
        } else {
            scope_usd / rows.len() as f64
        };
        let median_chat_usd = compute_median_usd(&rows);

        let timeline = match scope {
            Scope::Today => build_hourly_timeline(&rows),
            Scope::Month => build_daily_timeline(&rows, &data.month),
        };

        let models = build_model_slices(&rows);
        let top_chats = build_top_chats(&rows);

        Self {
            timeline,
            models,
            top_chats,
            io_split: IoSplit {
                input_tokens,
                output_tokens,
                input_pct,
                output_pct,
            },
            agent_split: AgentSplit {
                own_usd,
                subagent_usd,
                own_pct,
                subagent_pct,
            },
            pace,
            median_chat_usd,
            avg_chat_usd,
        }
    }
}

fn sanitize_nonneg(value: f64) -> f64 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn compute_median_usd(rows: &[&ChatRow]) -> f64 {
    if rows.is_empty() {
        return 0.0;
    }
    let mut costs: Vec<f64> = rows.iter().map(|r| sanitize_nonneg(r.total_usd)).collect();
    costs.sort_by(f64::total_cmp);
    let mid = costs.len() / 2;
    if costs.len() % 2 == 1 {
        costs[mid]
    } else {
        (costs[mid - 1] + costs[mid]) / 2.0
    }
}

#[derive(Default)]
struct BucketAcc {
    usd: f64,
    tokens: u64,
    chat_count: usize,
}

fn build_hourly_timeline(rows: &[&ChatRow]) -> Vec<TimelineBucket> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut by_hour: [BucketAcc; 24] = std::array::from_fn(|_| BucketAcc::default());
    let mut min_h: Option<usize> = None;
    let mut max_h: Option<usize> = None;

    for row in rows {
        let h = row.hour_local.map(|v| (v as usize).min(23)).unwrap_or(12);
        let acc = &mut by_hour[h];
        acc.usd += sanitize_nonneg(row.total_usd);
        acc.tokens = acc.tokens.saturating_add(row.total_tokens);
        acc.chat_count += 1;

        min_h = Some(min_h.map_or(h, |cur| cur.min(h)));
        max_h = Some(max_h.map_or(h, |cur| cur.max(h)));
    }

    let (Some(earliest), Some(latest)) = (min_h, max_h) else {
        return Vec::new();
    };

    let mut start = earliest.saturating_sub(1);
    let mut end = (latest + 1).min(23);
    while end - start + 1 < MIN_HOURLY_BUCKETS {
        if start > 0 && (end == 23 || earliest - start <= end - latest) {
            start -= 1;
        } else if end < 23 {
            end += 1;
        } else {
            break;
        }
    }

    (start..=end)
        .map(|h| {
            let acc = &by_hour[h];
            TimelineBucket {
                label: format_hour_short(h as u32),
                tooltip_title: format_hour_range(h as u32),
                usd: acc.usd,
                tokens: acc.tokens,
                chat_count: acc.chat_count,
            }
        })
        .collect()
}

fn resolve_row_date(row: &ChatRow, ledger_month: &str) -> Option<NaiveDate> {
    if !row.date_local.is_empty() {
        if let Ok(date) = NaiveDate::parse_from_str(&row.date_local, "%Y-%m-%d") {
            return Some(date);
        }
    }
    if let Some(day) = row.day_local {
        if !ledger_month.is_empty() {
            let candidate = format!("{ledger_month}-{day:02}");
            if let Ok(date) = NaiveDate::parse_from_str(&candidate, "%Y-%m-%d") {
                return Some(date);
            }
        }
    }
    None
}

fn build_daily_timeline(rows: &[&ChatRow], ledger_month: &str) -> Vec<TimelineBucket> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut by_date: BTreeMap<NaiveDate, BucketAcc> = BTreeMap::new();
    let mut unparsed: BTreeMap<String, BucketAcc> = BTreeMap::new();

    for row in rows {
        if let Some(date) = resolve_row_date(row, ledger_month) {
            let acc = by_date.entry(date).or_default();
            acc.usd += sanitize_nonneg(row.total_usd);
            acc.tokens = acc.tokens.saturating_add(row.total_tokens);
            acc.chat_count += 1;
        } else {
            let key = if row.date_local.is_empty() {
                "Unknown date".to_string()
            } else {
                row.date_local.clone()
            };
            let acc = unparsed.entry(key).or_default();
            acc.usd += sanitize_nonneg(row.total_usd);
            acc.tokens = acc.tokens.saturating_add(row.total_tokens);
            acc.chat_count += 1;
        }
    }

    let mut buckets = Vec::new();
    if let (Some(&start), Some(&end)) = (by_date.keys().next(), by_date.keys().next_back()) {
        let span_days = (end - start).num_days();
        if (0..=MAX_FILLED_DAY_SPAN).contains(&span_days) {
            let mut cur = start;
            while cur <= end {
                let acc = by_date.get(&cur);
                buckets.push(TimelineBucket {
                    label: cur.format("%b %-d").to_string(),
                    tooltip_title: cur.format("%a, %b %-d, %Y").to_string(),
                    usd: acc.map_or(0.0, |a| a.usd),
                    tokens: acc.map_or(0, |a| a.tokens),
                    chat_count: acc.map_or(0, |a| a.chat_count),
                });
                match cur.succ_opt() {
                    Some(next) => cur = next,
                    None => break,
                }
            }
        } else {
            for (date, acc) in by_date {
                buckets.push(TimelineBucket {
                    label: date.format("%b %-d").to_string(),
                    tooltip_title: date.format("%a, %b %-d, %Y").to_string(),
                    usd: acc.usd,
                    tokens: acc.tokens,
                    chat_count: acc.chat_count,
                });
            }
        }
    }

    for (key, acc) in unparsed {
        buckets.push(TimelineBucket {
            label: key.clone(),
            tooltip_title: key,
            usd: acc.usd,
            tokens: acc.tokens,
            chat_count: acc.chat_count,
        });
    }

    buckets
}

#[derive(Default)]
struct ModelAcc {
    usd: f64,
    tokens: u64,
    chats: HashSet<usize>,
}

fn build_model_slices(rows: &[&ChatRow]) -> Vec<ModelSlice> {
    let mut map: HashMap<&str, ModelAcc> = HashMap::new();

    for (row_idx, row) in rows.iter().enumerate() {
        let parent_family = if row.model_family.is_empty() {
            model_family(&row.model)
        } else {
            row.model_family.as_str()
        };

        if row.subagents.is_empty() {
            let entry = map.entry(parent_family).or_default();
            entry.usd += sanitize_nonneg(row.total_usd);
            entry.tokens = entry.tokens.saturating_add(row.total_tokens);
            entry.chats.insert(row_idx);
        } else {
            let entry = map.entry(parent_family).or_default();
            entry.usd += sanitize_nonneg(row.own_usd);
            let own_tokens = row.own_input_tokens.saturating_add(row.own_output_tokens);
            entry.tokens = entry.tokens.saturating_add(own_tokens);
            entry.chats.insert(row_idx);

            for sub in &row.subagents {
                let sub_family = model_family(&sub.model);
                let sub_entry = map.entry(sub_family).or_default();
                sub_entry.usd += sanitize_nonneg(sub.total_usd);
                sub_entry.tokens = sub_entry.tokens.saturating_add(sub.total_tokens);
                sub_entry.chats.insert(row_idx);
            }
        }
    }

    let total_usd: f64 = map.values().map(|a| a.usd).sum();
    let total_tokens: u64 = map
        .values()
        .fold(0u64, |acc, a| acc.saturating_add(a.tokens));

    let mut slices: Vec<ModelSlice> = map
        .into_iter()
        .map(|(name, acc)| {
            let share_pct = if total_usd > 0.0 {
                (acc.usd / total_usd * 100.0) as f32
            } else {
                0.0_f32
            };
            let token_share_pct = if total_tokens > 0 {
                (acc.tokens as f64 / total_tokens as f64 * 100.0) as f32
            } else {
                0.0_f32
            };
            ModelSlice {
                name: name.to_string(),
                usd: acc.usd,
                tokens: acc.tokens,
                share_pct,
                token_share_pct,
                chat_count: acc.chats.len(),
                color_idx: 0,
            }
        })
        .collect();

    slices.sort_by(|a, b| {
        b.usd
            .partial_cmp(&a.usd)
            .unwrap_or(Ordering::Equal)
            .then_with(|| b.tokens.cmp(&a.tokens))
            .then_with(|| a.name.cmp(&b.name))
    });

    for (idx, slice) in slices.iter_mut().enumerate() {
        slice.color_idx = idx;
    }

    slices
}

fn build_top_chats(rows: &[&ChatRow]) -> Vec<TopChatBar> {
    let mut sorted: Vec<&ChatRow> = rows.to_vec();
    sorted.sort_by(|a, b| {
        sanitize_nonneg(b.total_usd)
            .partial_cmp(&sanitize_nonneg(a.total_usd))
            .unwrap_or(Ordering::Equal)
            .then_with(|| b.total_tokens.cmp(&a.total_tokens))
            .then_with(|| b.updated_at.cmp(&a.updated_at))
            .then_with(|| a.id.cmp(&b.id))
    });

    sorted
        .into_iter()
        .take(TOP_CHAT_LIMIT)
        .map(|row| TopChatBar {
            id: row.id.clone(),
            title: row.title.clone(),
            model_label: display_model_name(&row.model),
            own_usd: sanitize_nonneg(row.own_usd),
            subagent_usd: sanitize_nonneg(row.subagent_usd),
            total_usd: sanitize_nonneg(row.total_usd),
            total_tokens: row.total_tokens,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{SubagentRow, Summary};

    fn make_empty_dashboard() -> DashboardData {
        DashboardData {
            month: "2026-12".to_string(),
            period_label: "2026-12".to_string(),
            billing_reset_day: 1,
            local_today: "2026-12-27".to_string(),
            available_months: vec!["2026-12".to_string()],
            available_period_labels: vec![("2026-12".to_string(), "2026-12".to_string())],
            ledger_months: vec!["2026-12".to_string()],
            updated_at: None,
            summary: Summary::default(),
            conversations: Vec::new(),
            model_stats: Vec::new(),
            hourly_buckets: Vec::new(),
            daily_buckets: Vec::new(),
            hourly_is_multi_day: false,
            ledger_mtime: None,
            ledger_mtimes: vec![None],
            config_mtime: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn make_chat(
        id: &str,
        title: &str,
        model: &str,
        date_local: &str,
        hour_local: Option<u32>,
        day_local: Option<u32>,
        own_in: u64,
        own_out: u64,
        own_usd: f64,
        subagents: Vec<SubagentRow>,
    ) -> ChatRow {
        let sub_in: u64 = subagents.iter().map(|s| s.input_tokens).sum();
        let sub_out: u64 = subagents.iter().map(|s| s.output_tokens).sum();
        let sub_usd: f64 = subagents.iter().map(|s| s.total_usd).sum();
        let input_tokens = own_in + sub_in;
        let output_tokens = own_out + sub_out;
        ChatRow {
            id: id.to_string(),
            title: title.to_string(),
            model: model.to_string(),
            model_family: model_family(model).to_string(),
            source_exact: false,
            first_seen_at: format!("{date_local}T12:00:00Z"),
            updated_at: format!("{date_local}T12:00:00Z"),
            date_local: date_local.to_string(),
            hour_local,
            day_local,
            own_input_tokens: own_in,
            own_output_tokens: own_out,
            input_tokens,
            cache_read_tokens: 0,
            output_tokens,
            total_tokens: input_tokens + output_tokens,
            own_usd,
            subagent_usd: sub_usd,
            total_usd: own_usd + sub_usd,
            subagents,
        }
    }

    fn make_sub(id: &str, model: &str, input: u64, output: u64, usd: f64) -> SubagentRow {
        SubagentRow {
            id: id.to_string(),
            model: model.to_string(),
            input_tokens: input,
            cache_read_tokens: 0,
            output_tokens: output,
            total_tokens: input + output,
            total_usd: usd,
            updated_at: "2026-12-27T18:00:00Z".to_string(),
        }
    }

    #[test]
    fn test_empty_dashboard_both_scopes() {
        let data = make_empty_dashboard();

        for scope in [Scope::Today, Scope::Month] {
            let snap = AnalyticsSnapshot::from_dashboard(&data, scope);
            assert!(snap.timeline.is_empty());
            assert!(snap.models.is_empty());
            assert!(snap.top_chats.is_empty());
            assert_eq!(snap.io_split.input_tokens, 0);
            assert_eq!(snap.io_split.output_tokens, 0);
            assert_eq!(snap.io_split.input_pct, 0.0_f32);
            assert_eq!(snap.io_split.output_pct, 0.0_f32);
            assert_eq!(snap.agent_split.own_usd, 0.0);
            assert_eq!(snap.agent_split.subagent_usd, 0.0);
            assert_eq!(snap.agent_split.own_pct, 0.0_f32);
            assert_eq!(snap.agent_split.subagent_pct, 0.0_f32);
            assert_eq!(snap.pace.monthly_sub_usd, DEFAULT_MONTHLY_SUB_USD);
            assert_eq!(snap.pace.scope_usd, 0.0);
            assert_eq!(snap.pace.month_usd, 0.0);
            assert_eq!(snap.pace.scope_multiple, 0.0);
            assert_eq!(snap.pace.month_multiple, 0.0);
            assert_eq!(snap.pace.remaining_to_even_usd, DEFAULT_MONTHLY_SUB_USD);
            assert_eq!(snap.median_chat_usd, 0.0);
            assert_eq!(snap.avg_chat_usd, 0.0);
        }
    }

    #[test]
    fn test_multi_chat_aggregation_today_and_month() {
        let mut data = make_empty_dashboard();
        data.summary.monthly_sub_usd = 100.0;
        data.summary.month_total_usd = 50.0;

        let c1 = make_chat(
            "c1",
            "Chat One",
            "gemini-4-neon-xhigh",
            "2026-12-27",
            Some(9),
            Some(27),
            100_000,
            20_000,
            4.0,
            vec![
                make_sub("s1", "gemini-helium-xhigh", 300_000, 50_000, 12.0),
                make_sub("s2", "gemini-4-neon-medium", 100_000, 30_000, 6.0),
            ],
        );
        let c2 = make_chat(
            "c2",
            "Chat Two",
            "gemini-4-neon-medium",
            "2026-12-27",
            Some(9),
            Some(27),
            50_000,
            10_000,
            2.0,
            vec![make_sub("s3", "gemini-4-carbon-high", 200_000, 40_000, 8.0)],
        );
        let c3 = make_chat(
            "c3",
            "Chat Three",
            "gemini-4-hydrogen-tiered-high",
            "2026-12-27",
            Some(10),
            Some(27),
            40_000,
            10_000,
            6.0,
            Vec::new(),
        );
        // Earlier day chat should appear in Month scope only.
        let c4 = make_chat(
            "c4",
            "Previous Day",
            "gemini-3.5-flash-lite",
            "2026-12-25",
            Some(20),
            Some(25),
            10_000,
            5_000,
            12.0,
            Vec::new(),
        );
        data.conversations = vec![c1, c2, c3, c4];

        let today = AnalyticsSnapshot::from_dashboard(&data, Scope::Today);
        // Today total: c1(22) + c2(10) + c3(6) = 38.0 (own 12.0, sub 26.0)
        assert!((today.pace.scope_usd - 38.0).abs() < 1e-6);
        assert!((today.pace.month_usd - 50.0).abs() < 1e-6);
        assert!((today.pace.scope_multiple - 0.38).abs() < 1e-6);
        assert!((today.pace.month_multiple - 0.50).abs() < 1e-6);
        assert!((today.pace.remaining_to_even_usd - 50.0).abs() < 1e-6);
        assert!((today.agent_split.own_usd - 12.0).abs() < 1e-6);
        assert!((today.agent_split.subagent_usd - 26.0).abs() < 1e-6);
        assert!((today.agent_split.own_pct - (12.0 / 38.0 * 100.0) as f32).abs() < 1e-3);
        assert!((today.median_chat_usd - 10.0).abs() < 1e-6);
        assert!((today.avg_chat_usd - (38.0 / 3.0)).abs() < 1e-6);

        // Today I/O: input 100+300+100+50+200+40 = 790k, output 20+50+30+10+40+10 = 160k
        assert_eq!(today.io_split.input_tokens, 790_000);
        assert_eq!(today.io_split.output_tokens, 160_000);
        assert!((today.io_split.input_pct + today.io_split.output_pct - 100.0_f32).abs() < 1e-3);

        // Today timeline: active hours 9..=10 padded to minimum 6 buckets
        assert_eq!(today.timeline.len(), 6);
        let h9 = today.timeline.iter().find(|b| b.label == "9a").unwrap();
        assert!((h9.usd - 32.0).abs() < 1e-6);
        assert_eq!(h9.chat_count, 2);
        let h10 = today.timeline.iter().find(|b| b.label == "10a").unwrap();
        assert!((h10.usd - 6.0).abs() < 1e-6);
        assert_eq!(h10.chat_count, 1);

        // Model family attribution (parent own + subagent own, distinct chat counts)
        // Neon: c1.own(4) + c1.s2(6) + c2.own(2) = 12, chats={c1,c2} (2)
        // Helium: c1.s1(12), chats={c1} (1)
        // Carbon: c2.s3(8), chats={c2} (1)
        // Hydrogen: c3(6), chats={c3} (1)
        assert_eq!(today.models.len(), 4);
        assert_eq!(today.models[0].name, "Gemini Helium");
        assert_eq!(today.models[0].color_idx, 0);
        assert_eq!(today.models[0].chat_count, 1);
        assert_eq!(today.models[1].name, "Gemini Neon");
        assert_eq!(today.models[1].color_idx, 1);
        assert_eq!(today.models[1].chat_count, 2);
        assert!((today.models[0].usd - 12.0).abs() < 1e-6);
        assert!((today.models[1].usd - 12.0).abs() < 1e-6);
        let share_sum: f32 = today.models.iter().map(|m| m.share_pct).sum();
        let tok_share_sum: f32 = today.models.iter().map(|m| m.token_share_pct).sum();
        assert!((share_sum - 100.0_f32).abs() < 1e-2);
        assert!((tok_share_sum - 100.0_f32).abs() < 1e-2);

        // Top chats sorted descending by total_usd
        assert_eq!(today.top_chats.len(), 3);
        assert_eq!(today.top_chats[0].id, "c1");
        assert_eq!(today.top_chats[0].model_label, "Gemini Neon (XHigh)");
        assert!((today.top_chats[0].own_usd - 4.0).abs() < 1e-6);
        assert!((today.top_chats[0].subagent_usd - 18.0).abs() < 1e-6);

        // Month scope fills Dec 25..=Dec 27 (3 buckets) and includes c4 (total 50.0)
        let month = AnalyticsSnapshot::from_dashboard(&data, Scope::Month);
        assert!((month.pace.scope_usd - 50.0).abs() < 1e-6);
        assert_eq!(month.median_chat_usd, 11.0); // sorted: [6, 10, 12, 22] -> (10+12)/2
        assert_eq!(month.timeline.len(), 3);
        assert_eq!(month.timeline[0].label, "Dec 25");
        assert!((month.timeline[0].usd - 12.0).abs() < 1e-6);
        assert_eq!(month.timeline[1].label, "Dec 26");
        assert_eq!(month.timeline[1].usd, 0.0);
        assert_eq!(month.timeline[2].label, "Dec 27");
        assert!((month.timeline[2].usd - 38.0).abs() < 1e-6);
        assert_eq!(month.timeline[2].chat_count, 3);
    }

    #[test]
    fn test_top_chats_capped_at_seven_and_hour_bounds_padded() {
        let mut data = make_empty_dashboard();
        data.conversations = (0..10)
            .map(|i| {
                make_chat(
                    &format!("c{i}"),
                    &format!("Chat {i}"),
                    "gemini-4-neon-xhigh",
                    "2026-12-27",
                    Some(0),
                    Some(27),
                    1_000,
                    500,
                    i as f64 + 1.0,
                    Vec::new(),
                )
            })
            .collect();
        let snap = AnalyticsSnapshot::from_dashboard(&data, Scope::Today);
        assert_eq!(snap.top_chats.len(), 7);
        assert_eq!(snap.top_chats[0].id, "c9");
        assert_eq!(snap.top_chats[6].id, "c3");
        assert_eq!(snap.timeline.len(), 6);
        assert_eq!(snap.timeline[0].label, "12a");
        assert_eq!(snap.timeline[5].label, "5a");
    }
}
