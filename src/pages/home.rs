// src/pages/home.rs
use dioxus::prelude::*;
use crate::router::Route;
use crate::services::rpc::{
    get_latest_blocks, get_network_stats, get_latest_txs, get_consensus_latest,
    get_epochs_page, get_consensus_blocks,
    Transaction,
    Block, NetworkStats, ConsensusLatest, ApiEpoch, ConsensusHeader,
    shorten_hash, shorten_addr, unix_to_age, format_gas, format_wei_exact,
};
use crate::components::loading::{Loading, ErrorBox};
use crate::services::rpc::add_thousands_separators;
use crate::components::SearchBox;
/// See src/components/loading.rs -- a background loop's .set() call can
/// panic if it fires at the exact moment of a hard page navigation
/// (window.location.set_href, used by the search box), which tears down
/// the whole WASM app mid-flight. This loop refreshes every 30s and stays
/// alive for as long as HomePage is mounted, so it's a real (if rare) risk.
fn safe_set<T: 'static>(mut sig: Signal<T>, val: T) {
    if let Ok(mut w) = sig.try_write() {
        *w = val;
    }
}

#[component]
pub fn HomePage() -> Element {
    let mut blocks: Signal<Vec<Block>>           = use_signal(|| vec![]);
    let mut stats:  Signal<Option<NetworkStats>> = use_signal(|| None);
    let mut consensus_latest: Signal<Option<ConsensusLatest>> = use_signal(|| None);
    let mut recent_epochs_home: Signal<Vec<ApiEpoch>>        = use_signal(|| vec![]);
    let mut recent_consensus:   Signal<Vec<ConsensusHeader>> = use_signal(|| vec![]);
    let mut loading                              = use_signal(|| true);
    let mut error: Signal<Option<String>>        = use_signal(|| None);
    let mut last_updated: Signal<String>         = use_signal(|| "".to_string());
    let mut home_txs: Signal<Vec<Transaction>>   = use_signal(|| vec![]);
    let mut txs_loading                          = use_signal(|| true);
    // Tracks whether the MOST RECENT refresh actually succeeded -- the old
    // "LIVE" label was a hardcoded string that never changed once the page
    // loaded once, even if every background refresh afterward silently
    // failed (by design, to avoid flashing an error over stale-but-still-
    // useful data). This makes the label honest.
    let mut is_live: Signal<bool>                 = use_signal(|| false);

    use_effect(move || {
        wasm_bindgen_futures::spawn_local(async move {
            txs_loading.set(true);
            // Fetch stats, blocks, and transactions all in parallel — no more
            // sequential per-hash lookups, so blocks and txs update together.
            let (stats_res, blocks_res, txs_res, consensus_res) = futures::join!(
                get_network_stats(),
                get_latest_blocks(10),
                get_latest_txs(0, 10),
                get_consensus_latest(),
            );
            // Initial load: show an error banner if any fetch fails — there's
            // no prior data to fall back to.
            match stats_res {
                Ok(s)  => { stats.set(Some(s)); is_live.set(true); }
                Err(e) => { error.set(Some(e)); is_live.set(false); }
            }
            // Consensus round data is best-effort/supplementary -- never
            // blocks the page or shows an error banner if it fails.
            if let Ok(c) = consensus_res { consensus_latest.set(Some(c)); }
            match blocks_res {
                Ok(b)  => blocks.set(b),
                Err(e) => error.set(Some(e)),
            }
            match txs_res {
                Ok((t, _)) => home_txs.set(t),
                Err(e)     => error.set(Some(e)),
            }
            txs_loading.set(false);
            let now = js_sys::Date::new_0();
            last_updated.set(format!("{:02}:{:02}:{:02}",
                now.get_hours(), now.get_minutes(), now.get_seconds()));
            loading.set(false);
        });
    });

    // Independent, fetch-once-on-mount effects for the "Recent Epochs" and
    // "Recent Consensus" panels below -- these are a periodic glance, not a
    // live ticker (the Consensus Round stat card above already covers that),
    // so they don't need to join the 30s blocks/txs refresh loop.
    use_effect(move || {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok((items, _total)) = get_epochs_page(0, 10).await {
                recent_epochs_home.set(items);
            }
        });
    });
    use_effect(move || {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok((items, _total)) = get_consensus_blocks(0, 10).await {
                recent_consensus.set(items);
            }
        });
    });

    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(30_000).await;
            safe_set(txs_loading, true);
            // All three fetch in parallel, same as the initial load — keeps
            // blocks and transactions updating in lockstep on every tick.
            let (stats_res, blocks_res, txs_res, consensus_res, epochs_res, consensus_blocks_res) = futures::join!(
                get_network_stats(),
                get_latest_blocks(10),
                get_latest_txs(0, 10),
                get_consensus_latest(),
                get_epochs_page(0, 10),
                get_consensus_blocks(0, 10),
            );
            // Background refresh: on success, update data and clear any stale
            // error banner. On failure, log and silently keep the last-known-good
            // data on screen rather than surfacing a persistent error banner.
            if let Ok(c) = consensus_res { safe_set(consensus_latest, Some(c)); }
            // Recent Epochs / Recent Consensus panels: keep them in lockstep
            // with the rest of the page rather than freezing after first load.
            if let Ok((items, _)) = epochs_res { safe_set(recent_epochs_home, items); }
            if let Ok((items, _)) = consensus_blocks_res { safe_set(recent_consensus, items); }
            match stats_res {
                Ok(s)  => { safe_set(stats, Some(s)); safe_set(error, None); safe_set(is_live, true); }
                Err(e) => {
                    web_sys::console::warn_1(&format!("stats refresh failed: {e}").into());
                    safe_set(is_live, false);
                }
            }
            match blocks_res {
                Ok(b)  => { safe_set(blocks, b); safe_set(error, None); }
                Err(e) => { web_sys::console::warn_1(&format!("blocks refresh failed: {e}").into()); }
            }
            match txs_res {
                Ok((t, _)) => { safe_set(home_txs, t); safe_set(error, None); }
                Err(e)     => { web_sys::console::warn_1(&format!("txs refresh failed: {e}").into()); }
            }
            safe_set(txs_loading, false);
            let now = js_sys::Date::new_0();
            safe_set(last_updated, format!("{:02}:{:02}:{:02}",
                now.get_hours(), now.get_minutes(), now.get_seconds()));
        }
    });

    let indexer_label = crate::config::NETWORK.indexer_label;
    rsx! {
        div {
            // ── Hero with search ──────────────────────────────────────
            div { class: "hero",
                div { class: "hero-inner",
                    h1 { class: "hero-title",
                        "The "
                        span { class: "hero-title-accent", "Telcoin Network" }
                        " Explorer"
                    }
                    SearchBox {
                        id: "home-search".to_string(),
                        placeholder: "Search by address, tx hash, block number, token or contract".to_string(),
                        is_hero: true,
                    }
                }
            }
            // ── Stats + Panels ────────────────────────────────────────
            div { class: "home-content",
                div { class: "stats-strip-card",
                    if let Some(s) = stats.read().as_ref() {
                        div { class: "stat-row live-row",
                            div { class: "stat-icon-wrap",
                                svg { width:"20", height:"20", view_box:"0 0 24 24", fill:"none",
                                    stroke: if *is_live.read() { "#22c55e" } else { "#ef4444" },
                                    stroke_width:"1.5",
                                    stroke_linecap:"round", stroke_linejoin:"round",
                                    path { d:"M22 12h-4l-3 9L9 3l-3 9H2" }
                                }
                            }
                            div { class: "stat-row-body",
                                span { class: "stat-row-label", "EXPLORER" }
                                span {
                                    class: "stat-row-value live-value-inline",
                                    style: if !*is_live.read() { "color:#ef4444;" } else { "" },
                                    span { class: if *is_live.read() { "live-dot" } else { "live-dot" }, style: if !*is_live.read() { "background:#ef4444; box-shadow:none; animation:none;" } else { "" } }
                                    if *is_live.read() { "LIVE" } else { "STALE" }
                                }
                                span { class: "stat-row-sub",
                                    if !last_updated.read().is_empty() {
                                        { format!("Updated {}", last_updated.read()) }
                                    } else {
                                        "{indexer_label}"
                                    }
                                }
                            }
                        }
                        StatRow { label: "LATEST BLOCK",
                            value: format!("#{}", s.latest_block),
                            sub: Some("Telcoin Network".to_string()) }
                        StatRow { label: "CURRENT EPOCH",
                            value: format!("#{}", s.epoch_number.unwrap_or(0)),
                            sub: Some(crate::config::NETWORK.badge.to_string()) }
                        if let Some(c) = consensus_latest.read().as_ref() {
                            StatRow { label: "CONSENSUS ROUND",
                                value: format!("#{}", c.round),
                                sub: Some(format!("Output #{}", c.number)) }
                        }
                        StatRow { label: "VALIDATORS",
                            value: format!("{}", s.validator_count),
                            sub: Some("Active committee".to_string()) }
                        StatRow { label: "TOTAL TXNS",
                            value: add_thousands_separators(&s.total_txs.to_string()),
                            sub: Some("All time".to_string()) }
                    } else {
                        div { class: "stats-loading", "Loading network stats…" }
                    }
                }
                // ── Panels ────────────────────────────────────────────
                div { class: "dual-col",
                    // ── Latest Blocks ──────────────────────────────────
                    div { class: "panel",
                        div { class: "panel-header",
                            svg { width:"18", height:"18", view_box:"0 0 24 24", fill:"none",
                                stroke:"var(--tel-blue)", stroke_width:"1.5",
                                stroke_linecap:"round", stroke_linejoin:"round",
                                path { d:"M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z" }
                                path { d:"M3.27 6.96 12 12.01l8.73-5.05" }
                                path { d:"M12 22.08V12" }
                            }
                            span { class: "panel-title", "Latest Blocks" }
                        }
                        if *loading.read() {
                            Loading { msg: Some("Loading blocks…".to_string()) }
                        } else if let Some(err) = error.read().as_ref() {
                            ErrorBox { msg: err.clone() }
                        } else {
                            div { class: "home-table-header",
                                span { "BLOCK" }
                                span { "AGE" }
                                span { "TXNS" }
                                span { "GAS USED" }
                                span { "LEADER" }
                            }
                            ul { class: "data-list",
                                for block in blocks.read().iter() {
                                    li { class: "home-block-row",
                                        div { class: "hbr-block",
                                            div { class: "hbr-icon",
                                                svg { width:"13", height:"13", view_box:"0 0 24 24", fill:"none",
                                                    stroke:"var(--tel-blue)", stroke_width:"2",
                                                    stroke_linecap:"round", stroke_linejoin:"round",
                                                    path { d:"M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z" }
                                                }
                                            }
                                            Link { to: Route::BlockPage { block_number: block.number },
                                                span { class: "hash-cell", "{block.number}" }
                                            }
                                        }
                                        span { class: "hbr-age", "{unix_to_age(block.timestamp)}" }
                                        span { class: "hbr-txns",
                                            span { class: "tx-badge", "{block.transaction_count}" }
                                        }
                                        span { class: "hbr-gas",
                                            { format_gas(block.gas_used) }
                                            {
                                                if block.gas_limit > 0 {
                                                    let pct = block.gas_used as f64 / block.gas_limit as f64 * 100.0;
                                                    // Red = busy (>=80%), amber = moderate (50-80%), green = quiet (<50%).
                                                    let color = if pct >= 80.0 { "#ef4444" }
                                                        else if pct >= 50.0 { "var(--accent-yellow)" }
                                                        else { "var(--accent-green)" };
                                                    rsx! {
                                                        span { class: "hbr-gas-pct", style: "color:{color};",
                                                            { format!(" ({pct:.1}%)") }
                                                        }
                                                    }
                                                } else {
                                                    rsx! {}
                                                }
                                            }
                                        }
                                        div { class: "hbr-leader",
                                            Link { to: Route::AddressPage { address: block.validator.clone() },
                                                span { class: "hash-cell", "{shorten_addr(&block.validator)}" }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "panel-footer",
                                Link { to: Route::BlocksPage { page: 0 }, class: "panel-view-all-footer",
                                    "View All Blocks →"
                                }
                            }
                        }
                    }
                    // ── Latest Transactions ────────────────────────────
                    div { class: "panel",
                        div { class: "panel-header",
                            svg { width:"18", height:"18", view_box:"0 0 24 24", fill:"none",
                                stroke:"var(--tel-blue)", stroke_width:"2",
                                stroke_linecap:"round", stroke_linejoin:"round",
                                path { d:"M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" }
                                path { d:"M14 2v6h6" }
                                path { d:"M16 13H8" }
                                path { d:"M16 17H8" }
                                path { d:"M10 9H8" }
                            }
                            span { class: "panel-title", "Latest Transactions" }
                        }
                        if *loading.read() || *txs_loading.read() {
                            Loading { msg: Some("Loading transactions…".to_string()) }
                        } else if home_txs.read().is_empty() {
                            div { class: "panel-empty",
                                "No transactions in the latest 10 blocks"
                            }
                        } else {
                            div { class: "home-table-header home-tx-header",
                                span { "TX HASH" }
                                span { "METHOD" }
                                span { "BLOCK" }
                                span { "FROM" }
                                span { "TO" }
                                span { "VALUE" }
                            }
                            ul { class: "data-list",
                                for tx in home_txs.read().iter() {
                                    li { class: "home-tx-row",
                                        div { class: "htr-hash",
                                            div { class: "htr-icon",
                                                svg { width:"13", height:"13", view_box:"0 0 24 24", fill:"none",
                                                    stroke:"var(--tel-blue)", stroke_width:"2",
                                                    stroke_linecap:"round", stroke_linejoin:"round",
                                                    path { d:"M5 12h14" }
                                                    path { d:"m12 5 7 7-7 7" }
                                                }
                                            }
                                            Link { to: Route::TransactionPage { hash: tx.hash.clone() },
                                                span { class: "hash-cell", "{shorten_hash(&tx.hash)}" }
                                            }
                                        }
                                        span { class: "htr-method",
                                            {
                                                if let Some(ref di) = tx.decoded_input {
                                                    rsx! { span { class: "method-badge", "{di.method}" } }
                                                } else if tx.input == "0x" || tx.input.is_empty() {
                                                    rsx! { span { class: "method-badge method-transfer", "Transfer" } }
                                                } else {
                                                    rsx! { span { class: "method-badge method-unknown", "Contract Call" } }
                                                }
                                            }
                                        }
                                        span { class: "htr-block",
                                            if let Some(bn) = tx.block_number {
                                                Link { to: Route::BlockPage { block_number: bn },
                                                    span { class: "hash-cell", "#{bn}" }
                                                }
                                            }
                                        }
                                        div { class: "htr-from",
                                            Link { to: Route::AddressPage { address: tx.from.clone() },
                                                span { class: "hash-cell", "{shorten_addr(&tx.from)}" }
                                            }
                                        }
                                        div { class: "htr-to",
                                            {
                                                if let Some(ref to) = tx.to {
                                                    let to_clone = to.clone();
                                                    rsx! {
                                                        Link { to: Route::AddressPage { address: to_clone.clone() },
                                                            span { class: "hash-cell", "{shorten_addr(&to_clone)}" }
                                                        }
                                                    }
                                                } else {
                                                    rsx! { span { class: "method-badge", "Contract Create" } }
                                                }
                                            }
                                        }
                                        span { class: "htr-value",
                                            {
                                                if tx.value > 0 {
                                                    format!("{} TEL", format_wei_exact(tx.value))
                                                } else {
                                                    "0 TEL".to_string()
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "panel-footer",
                                Link { to: Route::TransactionsPage { page: 0 }, class: "panel-view-all-footer",
                                    "View All Transactions →"
                                }
                            }
                        }
                    }
                    // ── Recent Epochs ─────────────────────
                    div { class: "panel",
                        div { class: "panel-header",
                            svg { width:"18", height:"18", view_box:"0 0 24 24", fill:"none",
                                stroke:"var(--tel-blue)", stroke_width:"1.5",
                                stroke_linecap:"round", stroke_linejoin:"round",
                                circle { cx:"12", cy:"12", r:"10" }
                                path { d:"M12 6v6l4 2" }
                            }
                            span { class: "panel-title", "Recent Epochs" }
                        }
                        if recent_epochs_home.read().is_empty() {
                            Loading { msg: Some("Loading epochs…".to_string()) }
                        } else {
                            div { class: "mini-row-header cols-epochs",
                                span { "EPOCH" }
                                span { "STATUS" }
                                span { "BLOCK RANGE" }
                                span { "SIZE" }
                            }
                            for ep in recent_epochs_home.read().iter() {
                                div { class: "mini-row cols-epochs",
                                    Link { to: Route::EpochDetailPage { epoch_number: ep.epoch }, style: "display:flex; align-items:center; gap:4px;",
                                        div { class: "hbr-icon",
                                            svg { width:"13", height:"13", view_box:"0 0 24 24", fill:"none",
                                                stroke:"var(--tel-blue)", stroke_width:"2",
                                                stroke_linecap:"round", stroke_linejoin:"round",
                                                circle { cx:"12", cy:"12", r:"10" }
                                                path { d:"M12 6v6l4 2" }
                                            }
                                        }
                                        span { class: "hash-cell", "#{ep.epoch}" }
                                    }
                                    span {
                                        if ep.is_current {
                                            span { class: "chip pending", style:"font-size:10px;", "Live" }
                                        } else if ep.certified {
                                            span { class: "chip success", style:"font-size:10px;", "Certified" }
                                        } else {
                                            span { class: "chip failed", style:"font-size:10px;", "Uncertified" }
                                        }
                                    }
                                    span { style: "font-size:12px; color:var(--text-secondary);",
                                        if let Some(end) = ep.end_block {
                                            { format!("#{} – #{}", ep.start_block, end) }
                                        } else {
                                            { format!("#{} – …", ep.start_block) }
                                        }
                                    }
                                    span { style: "font-size:12px; color:var(--text-secondary);", "{ep.committee_size}" }
                                }
                            }
                            div { class: "panel-footer",
                                Link { to: Route::EpochsPage {}, class: "panel-view-all-footer",
                                    "View Epochs →"
                                }
                            }
                        }
                    }
                    // ── Recent Consensus ─────────────────
                    div { class: "panel",
                        div { class: "panel-header",
                            svg { width:"18", height:"18", view_box:"0 0 24 24", fill:"none",
                                stroke:"var(--tel-blue)", stroke_width:"1.5",
                                stroke_linecap:"round", stroke_linejoin:"round",
                                path { d:"M21 12a9 9 0 1 1-6.219-8.56" }
                                path { d:"M21 3v6h-6" }
                            }
                            span { class: "panel-title", "Recent Consensus" }
                        }
                        if recent_consensus.read().is_empty() {
                            Loading { msg: Some("Loading consensus rounds…".to_string()) }
                        } else {
                            div { class: "mini-row-header cols-consensus",
                                span { "ROUND" }
                                span { "EPOCH" }
                                span { "LEADER" }
                                span { "BATCHES" }
                            }
                            for c in recent_consensus.read().iter() {
                                div { class: "mini-row cols-consensus",
                                    Link { to: Route::ConsensusBlockPage { number: c.number }, style: "display:flex; align-items:center; gap:4px;",
                                        div { class: "hbr-icon",
                                            svg { width:"13", height:"13", view_box:"0 0 24 24", fill:"none",
                                                stroke:"var(--tel-blue)", stroke_width:"2",
                                                stroke_linecap:"round", stroke_linejoin:"round",
                                                path { d:"M21 12a9 9 0 1 1-6.219-8.56" }
                                                path { d:"M21 3v6h-6" }
                                            }
                                        }
                                        span { class: "hash-cell", "#{c.round}" }
                                    }
                                    span { style: "font-size:12px; color:var(--text-secondary);", "#{c.epoch}" }
                                    span { class: "hash-cell", style: "font-size:11px;", "{shorten_addr(&c.leader)}" }
                                    if c.batch_count > 0 {
                                        span { class: "tx-badge", "{c.batch_count}" }
                                    } else {
                                        span { style: "color:var(--text-muted); font-size:12px;", "—" }
                                    }
                                }
                            }
                            div { class: "panel-footer",
                                Link { to: Route::ConsensusPage { page: 0 }, class: "panel-view-all-footer",
                                    "View All Consensus →"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
#[component]
fn StatRow(label: String, value: String, sub: Option<String>) -> Element {
    let icon = match label.as_str() {
        "LATEST BLOCK" => rsx! {
            svg { width:"20", height:"20", view_box:"0 0 24 24", fill:"none", stroke:"currentColor", stroke_width:"1.5", stroke_linecap:"round", stroke_linejoin:"round",
                path { d:"M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z" }
                path { d:"M3.27 6.96 12 12.01l8.73-5.05" }
                path { d:"M12 22.08V12" }
            }
        },
        "CURRENT EPOCH" => rsx! {
            svg { width:"20", height:"20", view_box:"0 0 24 24", fill:"none", stroke:"currentColor", stroke_width:"1.5", stroke_linecap:"round", stroke_linejoin:"round",
                path { d:"M12 2L2 7l10 5 10-5-10-5z" }
                path { d:"M2 17l10 5 10-5" }
                path { d:"M2 12l10 5 10-5" }
            }
        },
        "VALIDATORS" => rsx! {
            svg { width:"20", height:"20", view_box:"0 0 24 24", fill:"none", stroke:"currentColor", stroke_width:"1.5", stroke_linecap:"round", stroke_linejoin:"round",
                path { d:"M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2" }
                circle { cx:"9", cy:"7", r:"4" }
                path { d:"M23 21v-2a4 4 0 0 0-3-3.87" }
                path { d:"M16 3.13a4 4 0 0 1 0 7.75" }
            }
        },
        "TOTAL TXNS" => rsx! {
            svg { width:"20", height:"20", view_box:"0 0 24 24", fill:"none", stroke:"currentColor", stroke_width:"1.5", stroke_linecap:"round", stroke_linejoin:"round",
                path { d:"M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" }
                path { d:"M14 2v6h6" }
                path { d:"M16 13H8" }
                path { d:"M16 17H8" }
                path { d:"M10 9H8" }
            }
        },
        "CONSENSUS ROUND" => rsx! {
            svg { width:"20", height:"20", view_box:"0 0 24 24", fill:"none", stroke:"currentColor", stroke_width:"1.5", stroke_linecap:"round", stroke_linejoin:"round",
                path { d:"M21 12a9 9 0 1 1-6.219-8.56" }
                path { d:"M21 3v6h-6" }
            }
        },
        _ => rsx! {
            svg { width:"20", height:"20", view_box:"0 0 24 24", fill:"none", stroke:"currentColor", stroke_width:"1.5", stroke_linecap:"round", stroke_linejoin:"round",
                circle { cx:"12", cy:"12", r:"10" }
                path { d:"M12 8v4" }
                path { d:"M12 16h.01" }
            }
        },
    };
    rsx! {
        div { class: "stat-row",
            div { class: "stat-icon-wrap", {icon} }
            div { class: "stat-row-body",
                span { class: "stat-row-label", "{label}" }
                span { class: "stat-row-value", "{value}" }
                if let Some(s) = sub {
                    span { class: "stat-row-sub", "{s}" }
                }
            }
        }
    }
}
