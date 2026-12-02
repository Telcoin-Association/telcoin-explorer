// src/components/epoch_close.rs
// "Epoch Close" section of the epoch detail page: rewards, slashes, base
// fees, validator set changes and the next epoch, as derived by the indexer
// for GET /epochs/{n}/close. All amounts use integer math; anything the
// indexer sends that is not a decimal amount shows as a dash instead of
// panicking.
use dioxus::prelude::*;
use crate::router::Route;
use crate::services::rpc::{
    ApiCloseBaseFee, ApiCommitteeSelected, ApiEpochClose, ApiNextEpoch, ApiValidatorChanges,
    format_gwei_exact, format_token_amount, format_wei_exact_commas, parse_wei,
};

const DASH: &str = "—";

const TIP_EXACT: &str = "Every section was derived, and for every validator whose stake did not change at this close the reward matches its balance change on chain.";
const TIP_PARTIAL: &str = "Rewards were derived, but some other sections could not be read for this epoch; the notes say which.";
const TIP_UNRECONCILED: &str = "The derived rewards may not match what the chain did at this close; the notes say which check failed.";
const TIP_NOT_SEATED: &str = "Not in the committee seated for this epoch.";
const TIP_MISMATCH: &str = "This validator's balance change at the close does not equal the computed reward.";
const TIP_NOT_CHECKED: &str = "This validator's stake changed at this close, so its balance change was not compared with the reward.";

const NOTE_UNRECONCILED: &str = "These rewards may not match what the chain did at this close; the notes below say which check failed.";
const NOTE_PARTIAL: &str = "Some sections could not be derived for this epoch; the notes below say which.";

/// Wei decimal string -> exact TEL with thousands separators. A value above
/// u128 goes through the string-based formatter; anything that is not plain
/// decimal digits (including empty) shows a dash.
fn tel(wei: &str) -> String {
    match parse_wei(wei) {
        Some(v) => format_wei_exact_commas(v),
        None if !wei.is_empty() && wei.bytes().all(|b| b.is_ascii_digit()) => {
            format_token_amount(wei, 18)
        }
        None => DASH.to_string(),
    }
}

fn tel_opt(wei: Option<&String>) -> String {
    wei.map_or_else(|| DASH.to_string(), |w| tel(w))
}

/// Basis points as a percentage: 2627 -> "26.27%".
fn bp_pct(bp: u128) -> String {
    format!("{}.{:02}%", bp / 100, bp % 100)
}

/// part / total in basis points, floored. None when total is 0.
fn share_bp(part: u64, total: u64) -> Option<u128> {
    if total == 0 {
        None
    } else {
        Some(u128::from(part) * 10_000 / u128::from(total))
    }
}

/// Change from `current` to `next` in basis points of `current`, signed by
/// the direction of the change. A dash when either side is missing or
/// `current` is 0.
fn fee_change(current: Option<u64>, next: Option<u64>) -> String {
    match (current, next) {
        (Some(c), Some(n)) if c > 0 => {
            let diff = i128::from(n) - i128::from(c);
            let bp = (diff * 10_000 / i128::from(c)).unsigned_abs();
            let sign = if diff > 0 { "+" } else if diff < 0 { "-" } else { "" };
            format!("{sign}{}", bp_pct(bp))
        }
        _ => DASH.to_string(),
    }
}

fn gwei_opt(wei: Option<u64>) -> String {
    wei.map_or_else(|| DASH.to_string(), format_gwei_exact)
}

fn strategy_label(s: &str) -> String {
    match s {
        "eip1559" => "EIP-1559".to_string(),
        "static" => "Static".to_string(),
        "" => DASH.to_string(),
        other => other.to_string(),
    }
}

/// 86400 -> "24h", 5430 -> "1h 30m 30s".
fn duration_label(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let mut parts = Vec::new();
    if h > 0 { parts.push(format!("{h}h")); }
    if m > 0 { parts.push(format!("{m}m")); }
    if s > 0 || parts.is_empty() { parts.push(format!("{s}s")); }
    parts.join(" ")
}

fn plural(n: u64, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// Shown instead of the panel while the epoch is still running.
#[component]
pub fn EpochClosePending() -> Element {
    rsx! {
        div { class: "detail-panel", style: "margin-bottom:20px;",
            div { class: "detail-panel-title", "Epoch Close" }
            div { class: "close-text", "Close results appear once this epoch ends." }
        }
    }
}

#[component]
pub fn EpochClosePanel(close: ApiEpochClose) -> Element {
    let unavailable = close.status == "unavailable";
    // number 0 with an empty hash is the serde default, not a real block.
    let closing_block = (close.closing_block.number != 0 || !close.closing_block.hash.is_empty())
        .then_some(close.closing_block.number);
    let unreconciled = close.reconciled == Some(false);
    let partial = close.status == "partial";
    // reconciled == true already implies no mismatching row; checking the
    // rows too keeps "Exact" off a body that contradicts itself.
    let exact = close.status == "complete"
        && close.reconciled == Some(true)
        && !close.validators.iter().any(|v| v.balance_delta_matches == Some(false));

    rsx! {
        div { class: "detail-panel", style: "margin-bottom:20px;",
            div { class: "detail-panel-title close-head",
                span { "Epoch Close" }
                if unreconciled {
                    span { class: "chip pending", title: TIP_UNRECONCILED, "Unreconciled" }
                }
                if partial {
                    span { class: "chip info", title: TIP_PARTIAL, "Partial" }
                }
                if exact {
                    span { class: "chip success", title: TIP_EXACT, "Exact" }
                }
                if let Some(n) = closing_block {
                    span { class: "close-head-link",
                        Link { to: Route::BlockPage { block_number: n },
                            span { class: "hash-cell", "Closing block #{n}" }
                        }
                    }
                }
            }
            if unreconciled {
                div { class: "close-text", "{NOTE_UNRECONCILED}" }
            }
            if partial {
                div { class: "close-text", "{NOTE_PARTIAL}" }
            }
            if unavailable {
                div { class: "close-text", "Close results cannot be derived by this indexer for this epoch." }
            } else {
                {summary_cards(&close)}
                {rewards_section(&close)}
                {slashes_section(&close)}
                if let Some(fees) = &close.base_fees {
                    {base_fees_section(fees)}
                }
                if let Some(changes) = &close.validator_changes {
                    {changes_section(changes)}
                }
                if let Some(next) = &close.next_epoch {
                    {next_epoch_section(next)}
                }
                if let Some(selected) = &close.committee_selected {
                    {committee_selected_section(selected)}
                }
            }
            if !close.notes.is_empty() {
                div { class: "close-section",
                    div { class: "close-section-title", "Notes" }
                    ul { class: "close-notes",
                        for note in close.notes.iter() {
                            li { "{note}" }
                        }
                    }
                }
            }
        }
    }
}

/// A stat-card value: the amount followed by a TEL unit, or a dash alone.
fn tel_value(amount: Option<String>) -> Element {
    rsx! {
        div { class: "epoch-stat-value",
            if let Some(a) = amount {
                "{a}"
                span { class: "addr-balance-unit", "TEL" }
            } else {
                "{DASH}"
            }
        }
    }
}

fn summary_cards(close: &ApiEpochClose) -> Element {
    let headers = close.total_consensus_headers.map_or_else(|| DASH.to_string(), |h| h.to_string());
    let headers_sub = match close.consensus_output_count {
        Some(o) if Some(o) != close.total_consensus_headers => {
            plural(o, "consensus output", "consensus outputs")
        }
        _ => "Counted for rewards".to_string(),
    };
    let iss = close.issuance.as_ref();
    let pool = iss.map(|i| tel(&i.pool));
    let distributed = iss.map(|i| tel(&i.distributed));
    let carried = iss.map(|i| tel(&i.undistributed_after));
    let pool_sub = iss.map_or_else(
        || "Not available".to_string(),
        |i| format!("{} issued + {} carried in", tel(&i.epoch_issuance), tel(&i.undistributed_before)),
    );
    let paid = close.validators.iter()
        .filter(|v| v.reward.as_deref().and_then(parse_wei).is_some_and(|r| r > 0))
        .count() as u64;
    let distributed_sub = if iss.is_some() {
        format!("Paid to {}", plural(paid, "validator", "validators"))
    } else {
        "Not available".to_string()
    };
    let carried_sub = if iss.is_some() {
        format!("Carried into epoch {}", close.epoch.saturating_add(1))
    } else {
        "Not available".to_string()
    };

    rsx! {
        div { class: "epoch-stat-grid close-stats",
            div { class: "epoch-stat-card accent-blue",
                div { class: "epoch-stat-label", "Consensus Headers" }
                div { class: "epoch-stat-value", "{headers}" }
                div { class: "epoch-stat-sub", "{headers_sub}" }
            }
            div { class: "epoch-stat-card accent-green",
                div { class: "epoch-stat-label", "Issuance Pool" }
                {tel_value(pool)}
                div { class: "epoch-stat-sub", "{pool_sub}" }
            }
            div { class: "epoch-stat-card accent-purple",
                div { class: "epoch-stat-label", "Distributed" }
                {tel_value(distributed)}
                div { class: "epoch-stat-sub", "{distributed_sub}" }
            }
            div { class: "epoch-stat-card accent-cyan",
                div { class: "epoch-stat-label", "Carried Over" }
                {tel_value(carried)}
                div { class: "epoch-stat-sub", "{carried_sub}" }
            }
        }
    }
}

struct RewardRow {
    address: String,
    headers: u64,
    share: String,
    /// Bar width, capped at 100%; None when the total is 0.
    bar: Option<String>,
    reward: String,
    unclaimed: String,
    row_class: &'static str,
    not_seated: bool,
    mismatch: bool,
    /// balance_delta_matches is None: the check was skipped.
    not_checked: bool,
}

fn rewards_section(close: &ApiEpochClose) -> Element {
    let total = close.total_consensus_headers.unwrap_or_else(|| {
        close.validators.iter().fold(0u64, |acc, v| acc.saturating_add(v.consensus_header_count))
    });
    let rows: Vec<RewardRow> = close.validators.iter().map(|v| {
        let bp = share_bp(v.consensus_header_count, total);
        RewardRow {
            address: v.address.clone(),
            headers: v.consensus_header_count,
            share: bp.map_or_else(|| DASH.to_string(), bp_pct),
            bar: bp.map(|b| bp_pct(b.min(10_000))),
            reward: tel_opt(v.reward.as_ref()),
            unclaimed: tel_opt(v.unclaimed_rewards_after.as_ref()),
            row_class: if v.consensus_header_count == 0 { "close-row-muted" } else { "" },
            not_seated: v.in_committee == Some(false),
            mismatch: v.balance_delta_matches == Some(false),
            not_checked: v.balance_delta_matches.is_none(),
        }
    }).collect();

    rsx! {
        div { class: "close-section",
            div { class: "close-section-title", "Rewards by Validator" }
            if rows.is_empty() {
                div { class: "close-text", "No validators recorded for this epoch." }
            } else {
                div { class: "table-wrapper",
                    table { class: "tx-table",
                        thead { tr {
                            th { "VALIDATOR" }
                            th { "HEADERS" }
                            th { "HEADER SHARE" }
                            th { "REWARD (TEL)" }
                            th { "UNCLAIMED AFTER CLOSE (TEL)" }
                        } }
                        tbody {
                            for r in rows {
                                tr { class: r.row_class,
                                    td { "data-label": "Validator", class: "close-wrap",
                                        div { class: "close-cell",
                                            Link { to: Route::AddressPage { address: r.address.clone() },
                                                span { class: "hash-cell", "{r.address}" }
                                            }
                                            if r.not_seated {
                                                span { class: "chip info", title: TIP_NOT_SEATED, "not seated" }
                                            }
                                            if r.mismatch {
                                                span { class: "chip pending", title: TIP_MISMATCH, "balance mismatch" }
                                            }
                                            if r.not_checked {
                                                span { class: "chip info", title: TIP_NOT_CHECKED, "not checked" }
                                            }
                                        }
                                    }
                                    td { "data-label": "Headers", class: "td-mono", "{r.headers}" }
                                    td { "data-label": "Header share",
                                        div { class: "close-cell",
                                            span { class: "td-mono", "{r.share}" }
                                            if let Some(w) = &r.bar {
                                                div { class: "leader-bar-wrap",
                                                    div { class: "leader-bar-fill", style: "width:{w}" }
                                                }
                                            }
                                        }
                                    }
                                    td { "data-label": "Reward (TEL)", class: "td-mono close-wrap", "{r.reward}" }
                                    td { "data-label": "Unclaimed after close (TEL)", class: "td-mono close-wrap", "{r.unclaimed}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn slashes_section(close: &ApiEpochClose) -> Element {
    rsx! {
        div { class: "close-section",
            div { class: "close-section-title", "Slashes" }
            if close.slashes.is_empty() {
                div { class: "close-text", "None this epoch" }
            } else {
                div { class: "table-wrapper",
                    table { class: "tx-table",
                        thead { tr { th { "VALIDATOR" } th { "AMOUNT (TEL)" } } }
                        tbody {
                            for s in close.slashes.iter() {
                                tr {
                                    td { "data-label": "Validator", class: "close-wrap",
                                        Link { to: Route::AddressPage { address: s.address.clone() },
                                            span { class: "hash-cell", "{s.address}" }
                                        }
                                    }
                                    td { "data-label": "Amount (TEL)", class: "td-mono close-wrap", {tel(&s.amount)} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn base_fees_section(fees: &[ApiCloseBaseFee]) -> Element {
    rsx! {
        div { class: "close-section",
            div { class: "close-section-title", "Next Base Fees" }
            if fees.is_empty() {
                div { class: "close-text", "No workers recorded for this epoch." }
            } else {
                div { class: "table-wrapper",
                    table { class: "tx-table",
                        thead { tr {
                            th { "WORKER" }
                            th { "STRATEGY" }
                            th { "THIS EPOCH (GWEI)" }
                            th { "NEXT EPOCH (GWEI)" }
                            th { "CHANGE" }
                        } }
                        tbody {
                            for f in fees.iter() {
                                tr {
                                    td { "data-label": "Worker", class: "td-mono", "{f.worker_id}" }
                                    td { "data-label": "Strategy", {strategy_label(&f.strategy)} }
                                    td { "data-label": "This Epoch (gwei)", class: "td-mono", {gwei_opt(f.current)} }
                                    td { "data-label": "Next Epoch (gwei)", class: "td-mono", {gwei_opt(f.next)} }
                                    td { "data-label": "Change", class: "td-mono", {fee_change(f.current, f.next)} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn changes_section(changes: &ApiValidatorChanges) -> Element {
    let rows: Vec<(String, String)> = changes.activated.iter().map(|a| (a.clone(), "Activated".to_string()))
        .chain(changes.exited.iter().map(|a| (a.clone(), "Exited".to_string())))
        .chain(changes.retired.iter().map(|a| (a.clone(), "Retired".to_string())))
        .chain(changes.stake_version_changed.iter().map(|c| {
            (c.address.clone(), format!("Stake version {} → {}", c.from, c.to))
        }))
        .collect();

    rsx! {
        div { class: "close-section",
            div { class: "close-section-title", "Validator Set Changes" }
            if rows.is_empty() {
                div { class: "close-text", "No changes" }
            } else {
                div { class: "table-wrapper",
                    table { class: "tx-table",
                        thead { tr { th { "VALIDATOR" } th { "CHANGE" } } }
                        tbody {
                            for (addr, change) in rows {
                                tr {
                                    td { "data-label": "Validator", class: "close-wrap",
                                        Link { to: Route::AddressPage { address: addr.clone() },
                                            span { class: "hash-cell", "{addr}" }
                                        }
                                    }
                                    td { "data-label": "Change", "{change}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn next_epoch_section(next: &ApiNextEpoch) -> Element {
    rsx! {
        div { class: "close-section",
            div { class: "close-section-title", "Next Epoch" }
            div { class: "detail-table",
                div { class: "detail-row",
                    div { class: "detail-key", "Epoch" }
                    div { class: "detail-val",
                        Link { to: Route::EpochDetailPage { epoch_number: next.epoch },
                            span { class: "hash-cell", "#{next.epoch}" }
                        }
                    }
                }
                div { class: "detail-row",
                    div { class: "detail-key", "Start Block" }
                    div { class: "detail-val",
                        Link { to: Route::BlockPage { block_number: next.start_block },
                            span { class: "hash-cell", "#{next.start_block}" }
                        }
                    }
                }
                div { class: "detail-row",
                    div { class: "detail-key", "Duration" }
                    div { class: "detail-val", {duration_label(next.epoch_duration)} }
                }
                div { class: "detail-row",
                    div { class: "detail-key", "Issuance" }
                    div { class: "detail-val", {format!("{} TEL", tel(&next.epoch_issuance))} }
                }
                div { class: "detail-row",
                    div { class: "detail-key", "Stake Version" }
                    div { class: "detail-val", "{next.stake_version}" }
                }
                div { class: "detail-row",
                    div { class: "detail-key", "Committee Size" }
                    div { class: "detail-val", {plural(next.committee.len() as u64, "validator", "validators")} }
                }
            }
        }
    }
}

fn committee_selected_section(selected: &ApiCommitteeSelected) -> Element {
    rsx! {
        div { class: "close-section",
            div { class: "close-section-title", "Committee selected for epoch {selected.epoch}" }
            if selected.committee.is_empty() {
                div { class: "close-text", "No committee recorded." }
            } else {
                div { class: "table-wrapper",
                    table { class: "tx-table",
                        thead { tr { th { "VALIDATOR ADDRESS" } } }
                        tbody {
                            for addr in selected.committee.iter() {
                                tr {
                                    td { "data-label": "Validator", class: "close-wrap",
                                        Link { to: Route::AddressPage { address: addr.clone() },
                                            span { class: "hash-cell", "{addr}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
