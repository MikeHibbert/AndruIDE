//! The overview (your machines first: what's running on each, then the agent
//! sessions across them) and the jobs page (with how busy the runners are).

use std::time::Instant;

use gpui::{AnyElement, Context, Div, FontWeight, Hsla, ScrollHandle, SharedString, Stateful, Window, div, prelude::*, px, relative};

use super::format;
use super::github::Load;
use super::kit::{self, Button, ButtonStyle, card, chip, icon, meter, section_title};
use super::theme::{ActiveTheme, mono_font, Theme};
use super::root::{Route, Root};
use crate::fleet::model::{Job, Machine, Snapshot};
use crate::fleet::sessions::{Mark, SessionInfo};

const CARD_MIN_WIDTH: f32 = 300.;
const GAP: f32 = 14.;
const PAGE_PADDING: f32 = 28.;
/// Lines in a machine card's "what's running" list.
const NOW_ROWS: usize = 3;
const NOW_ROW_H: f32 = 26.;

/// A scrollable page body with consistent padding.
/// A page that does not scroll as a whole: the regions inside it scroll
/// instead. WHY (Father, 12 Dec 2026: "it doesnt scroll the chat or the
/// session list"): `page()` is the whole-page scroll box, so a page whose
/// composer must stay in view has to hold its own scrolling areas.
pub(super) fn page_fixed(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .size_full()
        .px(px(PAGE_PADDING))
        .pt(px(22.))
        .pb(px(40.))
        .flex()
        .flex_col()
        .gap(px(26.))
}

pub(super) fn page(id: &'static str, scroll: &ScrollHandle) -> Stateful<Div> {
    div()
        .id(id)
        .size_full()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .px(px(PAGE_PADDING))
        .pt(px(22.))
        .pb(px(40.))
        .flex()
        .flex_col()
        .gap(px(26.))
}

impl Root {
    pub(super) fn render_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The lite runs read feeds the Needs-you card below (Father, 13 Nov
        // 2026: "Those needs need you could also be pop up on the overview
        // page for the user attention"). It's the cheap read - lite=1 - and
        // maybe_load_runs only fires it when the cache is empty or stale.
        // The /work/stats aggregate rides beside it (Father, 18 Nov 2026:
        // at-a-glance stats on the overview strip).
        self.maybe_load_runs(cx);
        self.maybe_load_work_stats(cx);
        self.maybe_load_rescue_reports(cx);
        let theme = cx.theme();
        let s = self.snapshot.clone();
        let content_width = f32::from(window.viewport_size().width) - self.sidebar_width - PAGE_PADDING * 2.;

        let mut body = page("overview-page", &self.page_scroll).child(self.overview_header(&theme, &s, cx));
        if let Some(err) = &s.inventory.error {
            body = body.child(callout(&theme, "error", "config.toml has an error", err.clone(), None));
        }
        if s.attention.iter().any(|a| !on_cards(a)) {
            body = body.child(self.heads_up(&theme, &s, content_width, cx));
        }
        body = body.child(self.overview_valley(&theme, cx));        body.child(self.render_machine_grid(&theme, &s, content_width, cx)).child(self.render_agents(&theme, &s, cx))
    }

    /// (Re)reads the valley's /work/stats aggregate (Father 18 Nov 2026:
    /// "the valley section on the overview page could do with showing some
    /// 'at a glance' stats too"). The cheap counter read - the heavy board
    /// read stays on the Valley page.
    fn load_work_stats(&mut self, cx: &mut Context<Self>) {
        self.valley_stats = Some(Load::Loading);
        self.valley_stats_at = Some(Instant::now());
        let valley = crate::valley::Valley::from_parts(self.engine.settings().valley.clone());
        if !valley.configured() {
            self.valley_stats = Some(Load::Failed("not-configured".into()));
            cx.notify();
            return;
        }
        let job = self.engine.runtime().spawn(async move { valley.work_stats().await });
        let task = cx.spawn(async move |this, cx| {
            let result = job.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                this.valley_stats = Some(match result {
                    Ok(stats) => Load::Ready(stats),
                    Err(e) => Load::Failed(e),
                });
                cx.notify();
            });
        });
        self.track(task);
    }

    /// Stats when missing or stale (60s; a Failed read retries after 15s -
    /// same windows as the runs read); never while loading.
    fn maybe_load_work_stats(&mut self, cx: &mut Context<Self>) {
        let loading = matches!(self.valley_stats, Some(Load::Loading));
        let failed = matches!(self.valley_stats, Some(Load::Failed(_)));
        let window = if failed { 15 } else { 60 };
        let stale = self.valley_stats.is_none() || self.valley_stats_at.is_some_and(|t| t.elapsed().as_secs() > window);
        if !loading && stale {
            self.load_work_stats(cx);
        }
    }

    /// The valley strip: what Andrew's campfire holds, in one line, leading
    /// the page (Father, 12 Nov 2026: the overview "doesn't really give me an
    /// overview of anything other than a locally found machine"). Reads only
    /// what is already cached — Overview never fires the heavy work-board
    /// read itself; the deep reads live on the Valley and Campfires pages.
    fn overview_valley(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let items: Option<&Vec<crate::valley::WorkItem>> = match &self.valley_data {
            Some(super::github::Load::Ready(v)) => Some(&v.items),
            _ => None,
        };
        let runs: Option<&Vec<crate::valley::RunSummary>> = match &self.valley_runs {
            Some(super::github::Load::Ready(r)) => Some(r),
            _ => None,
        };
        // At-a-glance line (Father 18 Nov 2026): the cheap /work/stats read
        // leads when it is ready; the cached deep reads fill the gap before
        // it lands, so the strip is never empty while it loads.
        let stats_note: Option<String> = match &self.valley_stats {
            None | Some(Load::Loading) => Some("Reading the valley's counters.".into()),
            Some(Load::Failed(e)) => Some(format!("The valley's counters: {e}")),
            Some(Load::Ready(_)) => None,
        };
        let mut parts: Vec<String> = Vec::new();
        if let Some(Load::Ready(s)) = &self.valley_stats {
            if s.work.running > 0 {
                parts.push(format!("{} running", s.work.running));
            }
            if s.work.blocked > 0 {
                parts.push(format!("{} blocked", s.work.blocked));
            }
            if s.work.pending > 0 {
                parts.push(format!("{} waiting", s.work.pending));
            }
            if s.work.failed > 0 {
                parts.push(format!("{} failed", s.work.failed));
            }
            if s.work.done_today > 0 {
                parts.push(format!("{} done today", s.work.done_today));
            }
            if s.runs.needs_you > 0 {
                parts.push(format!(
                    "{} need{} you",
                    s.runs.needs_you,
                    if s.runs.needs_you == 1 { "s" } else { "" }
                ));
            }
            if s.runs.running > 0 {
                parts.push(format!("{} campfires lit", s.runs.running));
            }
        }
        if parts.is_empty() {
            // Pre-stats cached fallback: the deep reads the Overview already
            // holds - never fired here (the cached-only rule, Father 12 Nov
            // 2026); the stats read above is the only Overview-fired call.
            if let Some(items) = items {
                let running = items.iter().filter(|i| i.status == "running").count();
                let blocked = items.iter().filter(|i| i.status == "blocked").count();
                let pending = items.iter().filter(|i| i.status == "pending").count();
                if running > 0 {
                    parts.push(format!("{running} running"));
                }
                if blocked > 0 {
                    parts.push(format!("{blocked} blocked"));
                }
                if pending > 0 {
                    parts.push(format!("{pending} waiting"));
                }
            }
            if let Some(runs) = runs {
                let need = crate::valley::need_you(runs);
                let lit = runs.iter().filter(|r| r.status == "running").count();
                if need > 0 {
                    parts.push(format!("{need} need{} you", if need == 1 { "s" } else { "" }));
                }
                if lit > 0 {
                    parts.push(format!("{lit} campfires lit"));
                }
            }
        }
        let summary = if parts.is_empty() {
            stats_note.clone().unwrap_or_else(|| "The valley reports an empty board.".into())
        } else {
            parts.join(" · ")
        };
        // Blocked jobs ride the attention card too (Father, 14 Nov 2026:
        // "Blocked jobs should also show up in the needs your attention thing
        // on the overview page."). Same cached-only rule: the board slice the
        // overview already holds, never a fired read.
        let empty_board: Vec<crate::valley::WorkItem> = Vec::new();
        let board: &[crate::valley::WorkItem] = items
            .map(|v| v.as_slice())
            .unwrap_or(&empty_board);
        let empty_receipts: Vec<crate::valley::RescueReceipt> = Vec::new();
        let receipts: &[crate::valley::RescueReceipt] = match &self.rescue_reports {
            Some(Load::Ready(r)) => r.receipts.as_slice(),
            _ => &empty_receipts,
        };
        let attention = self.overview_needs_you(theme, runs.map(Vec::as_slice).unwrap_or(&[]), board, receipts, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(attention)
            .child(
                card(&theme)
                    .p(px(14.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child("The valley"))
                            .child(div().text_size(px(11.5)).text_color(theme.text_muted).child(summary)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(px(8.))
                            .child(
                                // Named for what it opens (Father 18 Nov
                                // 2026: the nav calls it the Work Board).
                                Button::new("ov-valley", "Work Board")
                                    .tooltip("The work board")
                                    .on_click(cx.listener(
                                        |this: &mut Root, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Root>| {
                                            this.navigate(Route::Valley, window, cx)
                                        },
                                    )),
                            )
                            .child(
                                Button::new("ov-campfires", "Campfires")
                                    .tooltip("What the campers are doing now")
                                    .on_click(cx.listener(
                                        |this: &mut Root, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Root>| {
                                            this.navigate(Route::Campfires, window, cx)
                                        },
                                    )),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// The attention card: runs held at a checkpoint plus blocked jobs,
    /// leading the Overview (Father, 13 Nov 2026: "Those needs need you could
    /// also be pop up on the overview page for the user attention"; 14 Nov
    /// 2026: "Blocked jobs should also show up in the needs your attention
    /// thing on the overview page"). Same cached-only rule as the valley
    /// strip - it reads `valley_runs` and the board the overview already
    /// holds; it never fires a read; the lite reads live on the page above it.
    fn overview_needs_you(
        &self,
        theme: &Theme,
        runs: &[crate::valley::RunSummary],
        items: &[crate::valley::WorkItem],
        receipts: &[crate::valley::RescueReceipt],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const NOTE_SECS: u64 = 45;
        let waiting: Vec<&crate::valley::RunSummary> =
            runs.iter().filter(|r| r.status == "waiting_checkpoint").collect();
        let blocked: Vec<&crate::valley::WorkItem> =
            items.iter().filter(|i| i.status == "blocked").collect();
        let failed: Vec<&crate::valley::WorkItem> =
            items.iter().filter(|i| i.status == "failed").collect();
        let rescues: Vec<&crate::valley::RescueReceipt> = receipts
            .iter()
            .filter(|r| r.acked != Some(true) && !r.wake_id.trim().is_empty())
            .collect();
        if waiting.is_empty() && blocked.is_empty() && failed.is_empty() && rescues.is_empty() {
            return div().into_any_element();
        }
        let mut card = card(&theme)
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .border_1()
            .border_color(theme.accent);
        if !waiting.is_empty() {
            let rows = waiting.iter().take(3).enumerate().map(|(n, run)| {
                let ask = run
                    .waiting_ask()
                    .map(|a| a.question.trim().to_string())
                    .filter(|q| !q.is_empty())
                    .unwrap_or_else(|| "Waiting on your answer.".to_string());
                let camper = run.camper().to_string();
                let camper = if camper.is_empty() { "valley".into() } else { camper };
                let key = if run.id.trim().is_empty() { format!("row-{n}") } else { run.id.clone() };
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w(px(0.))
                    .child(kit::breathing(("ov-ny-flame", run.id.len()), kit::icon("flame", 11., theme.accent)))
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(140.))
                            .truncate()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.accent)
                            .child(run.kumbaya.clone()),
                    )
                    .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(11.5)).text_color(theme.text_muted).child(ask))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(10.5))
                            .text_color(theme.text_placeholder)
                            .child(camper),
                    )
                    .child(
                        Button::new(SharedString::from(format!("ov-answer-{key}")), "Open checkpoint")
                            .style(ButtonStyle::Primary)
                            .tooltip("Open the checkpoint to answer")
                            .on_click(cx.listener(
                                |this: &mut Root, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Root>| {
                                    this.navigate(Route::Campfires, window, cx)
                                },
                            )),
                    )
            });
            card = card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(kit::breathing("ov-ny-head", kit::icon("flame", 12., theme.accent)))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.accent)
                                .child(format!("{} waiting on your answer", waiting.len())),
                        ),
                )
                .children(rows);
        }
        if !blocked.is_empty() {
            // Each blocked row deep-links to the item's own page, like the
            // board cards do; the board stays the place to see the lane.
            let rows = blocked.iter().take(3).map(|item| {
                let open_id = item.id.clone();
                div()
                    .id(SharedString::from(format!("ov-bl-{}", item.id)))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w(px(0.))
                    .cursor_pointer()
                    .hover(|st| st.bg(theme.element_selected))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.navigate(Route::ValleyItem(open_id.clone()), window, cx)
                    }))
                    .child(kit::icon("circle-alert", 11., theme.warning))
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(140.))
                            .truncate()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(item.title.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .child(item.id.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(10.5))
                            .text_color(theme.text_placeholder)
                            .child(format!("p{}", item.priority)),
                    )
            });
            card = card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(kit::icon("circle-alert", 12., theme.warning))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.warning)
                                .child(format!("{} blocked on the work board", blocked.len())),
                        ),
                )
                .children(rows);
        }
        if !failed.is_empty() {
            let rows = failed.iter().take(3).map(|item| {
                let id = item.id.clone();
                let armed = self.armed_for(&id);
                div()
                    .id(SharedString::from(format!("ov-failed-{}", item.id)))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w(px(0.))
                    .child(kit::icon("circle-x", 11., theme.error))
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(140.))
                            .truncate()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(item.title.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .child(item.id.clone()),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("ov-retry-{}", item.id)),
                            if armed { "Confirm retry" } else { "Retry" },
                        )
                        .style(if armed { ButtonStyle::Primary } else { ButtonStyle::Outlined })
                        .tooltip("Ask the valley to retry this item")
                        .on_click(cx.listener(move |this, _, _, cx| this.triage_retry(id.clone(), cx))),
                    )
            });
            card = card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(kit::icon("circle-x", 12., theme.error))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.error)
                                .child(format!("{} failed — retry inline", failed.len())),
                        ),
                )
                .children(rows);
        }
        if !rescues.is_empty() {
            let rows = rescues.iter().take(3).map(|r| {
                let wake_id = r.wake_id.clone();
                let text = {
                    let p = r.proposal.trim();
                    if p.is_empty() { r.speak_to_andrew.trim() } else { p }
                };
                let text = if text.is_empty() { "The rescue agent flagged a failure." } else { text };
                let mut row = div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w(px(0.))
                    .child(kit::icon("triangle-alert", 11., theme.warning))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .child(text.to_string()),
                    );
                if !r.item_id.trim().is_empty() {
                    row = row.child(
                        div()
                            .flex_none()
                            .text_size(px(10.5))
                            .text_color(theme.text_placeholder)
                            .child(r.item_id.clone()),
                    );
                }
                row.child(
                    Button::new(SharedString::from(format!("ov-rescue-ack-{wake_id}")), "Acknowledge")
                        .style(ButtonStyle::Primary)
                        .tooltip("Mark this rescue report as seen")
                        .on_click(cx.listener(move |this, _, _, cx| this.rescue_ack_report(wake_id.clone(), cx))),
                )
            });
            card = card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(kit::icon("triangle-alert", 12., theme.warning))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.warning)
                                .child(format!(
                                    "{} rescue report{} to acknowledge",
                                    rescues.len(),
                                    if rescues.len() == 1 { "" } else { "s" }
                                )),
                        ),
                )
                .children(rows);
        }
        if let Some((text, error, at)) = &self.triage_note {
            if at.elapsed().as_secs() < NOTE_SECS {
                card = card.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(if *error { theme.error } else { theme.text_muted })
                        .child(text.clone()),
                );
            }
        }
        let mut footer = div().flex().justify_end().gap(px(8.));
        if !waiting.is_empty() {
            footer = footer.child(
                Button::new("ov-needyou-open", "Open Campfires")
                    .style(ButtonStyle::Outlined)
                    .tooltip("Answer the torches that wait")
                    .on_click(cx.listener(
                        |this: &mut Root, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Root>| {
                            this.navigate(Route::Campfires, window, cx)
                        },
                    )),
            );
        }
        if !blocked.is_empty() {
            footer = footer.child(
                Button::new("ov-blocked-open", "Open board")
                    .tooltip("The work board, blocked lane included")
                    .on_click(cx.listener(
                        |this: &mut Root, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Root>| {
                            this.navigate(Route::Valley, window, cx)
                        },
                    )),
            );
        }
        if !failed.is_empty() || !rescues.is_empty() {
            footer = footer.child(
                Button::new("ov-attention-triage", "Open Triage")
                    .tooltip("Retry, evidence and rescue reports")
                    .on_click(cx.listener(
                        |this: &mut Root, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Root>| {
                            this.navigate(Route::Triage, window, cx)
                        },
                    )),
            );
        }
        card.child(footer).into_any_element()
    }

    /// A greeting, then the day in one line: machines, agents, runners.
    fn overview_header(&self, theme: &Theme, s: &Snapshot, cx: &mut Context<Self>) -> impl IntoElement {
        use chrono::Timelike;
        let greeting = match chrono::Local::now().hour() {
            5..=11 => "Good morning",
            12..=17 => "Good afternoon",
            _ => "Good evening",
        };
        let plural = |n: usize, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
        let online = s.machines.iter().filter(|m| m.status == "online").count();
        let marks: Vec<Mark> = s.sessions.iter().map(SessionInfo::mark).collect();
        let count = |m: Mark| marks.iter().filter(|x| **x == m).count();
        let (working, needs_you, done) = (count(Mark::Working), count(Mark::NeedsYou) + count(Mark::Failed), count(Mark::Done));
        let mut parts = vec![plural(s.machines.len(), "machine"), format!("{online} online")];
        if working > 0 {
            parts.push(format!("{} working", plural(working, "agent")));
        }
        if needs_you > 0 {
            parts.push(format!("{needs_you} need{} you", if needs_you == 1 { "s" } else { "" }));
        }
        if done > 0 {
            parts.push(format!("{done} done"));
        }
        if s.counts.runners > 0 {
            parts.push(format!("{} of {} busy", s.counts.working, plural(s.counts.runners, "runner")));
        }
        let checked = match (s.check.running, s.check.finished_at) {
            (true, _) => "Checking your machines now…".to_string(),
            (false, Some(_)) => format!("Updated {}", format::ago(s.check.finished_at)),
            (false, None) => "Not updated yet".into(),
        };
        div()
            .flex()
            .items_end()
            .justify_between()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .min_w(px(0.))
                    .child(div().text_size(px(26.)).line_height(px(32.)).font_weight(FontWeight::SEMIBOLD).child(greeting))
                    .child(div().text_size(px(13.)).text_color(theme.text_muted).child(parts.join(" · ")))
                    .child(div().text_size(px(11.5)).text_color(theme.text_placeholder).child(checked)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(8.))
                    .child(
                        Button::new("ov-new-session", "New session")
                            .style(ButtonStyle::Primary)
                            .icon("square-terminal")
                            .on_click(cx.listener(|this, _, window, cx| this.show_new_session(None, window, cx))),
                    ),
            )
    }

    /// What needs a look, one compact line each; the first few unless opened.
    fn heads_up(&self, theme: &Theme, s: &Snapshot, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        const SHOWN: usize = 3;
        let items: Vec<_> = s.attention.iter().filter(|a| !on_cards(a)).collect();
        let hidden = if self.heads_up_open { 0 } else { items.len().saturating_sub(SHOWN) };
        let mut rows: Vec<AnyElement> = items
            .iter()
            .take(items.len() - hidden)
            .enumerate()
            .map(|(i, a)| {
                let color = theme.level(&a.level);
                let icon_name = match a.level.as_str() {
                    "error" => "circle-x",
                    "warning" => "triangle-alert",
                    _ => "info",
                };
                // A suggestion to connect directly can be turned down.
                let keep = a.action.as_ref().filter(|x| x.kind == "direct").and_then(|x| x.target.clone());
                let changing = keep.as_ref().is_some_and(|id| self.conn_changing.contains(id));
                let button = a.action.clone().map(|action| {
                    let main = Button::new(SharedString::from(format!("att-{}", a.id)), action.label.clone())
                        .style(ButtonStyle::Ghost)
                        .loading(changing)
                        .on_click(cx.listener(move |this, _, window, cx| this.run_attention_action(&action, window, cx)));
                    let keep = keep.clone().filter(|_| !changing).map(|id| {
                        Button::new(SharedString::from(format!("att-keep-{}", a.id)), "Keep ssh")
                            .style(ButtonStyle::Ghost)
                            .tooltip("Don't ask again. Connect directly from its page any time.")
                            .on_click(cx.listener(move |this, _, _, cx| this.keep_ssh(&id, cx)))
                    });
                    div().flex().flex_none().items_center().gap(px(2.)).children(keep).child(main).into_any_element()
                });
                // Explicit widths: GPUI 0.2 only ellipsizes text whose width it knows.
                let buttons_w = match (&button, &keep) {
                    (None, _) => 0.,
                    (Some(_), None) => 140.,
                    (Some(_), Some(_)) => 230.,
                };
                let text_w = (width - 2. - 28. - 14. - 12. - buttons_w).max(120.);
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(14.))
                    .py(px(8.))
                    .when(i > 0, |d| d.border_t_1().border_color(theme.border_variant))
                    .child(icon(icon_name, 14., color))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .child(div().w(px(text_w)).truncate().text_size(px(13.)).text_color(theme.text).child(a.title.clone()))
                            .when(!a.detail.is_empty(), |d| d.child(div().w(px(text_w)).truncate().text_size(px(11.5)).text_color(theme.text_placeholder).child(a.detail.clone()))),
                    )
                    .children(button)
                    .into_any_element()
            })
            .collect();
        if items.len() > SHOWN {
            let label = if hidden > 0 { format!("Show {hidden} more") } else { "Show fewer".to_string() };
            rows.push(
                div()
                    .id("heads-up-more")
                    .px(px(14.))
                    .py(px(7.))
                    .border_t_1()
                    .border_color(theme.border_variant)
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(theme.text_accent)
                    .hover(|st| st.bg(theme.ghost_hover))
                    .child(label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.heads_up_open = !this.heads_up_open;
                        cx.notify()
                    }))
                    .into_any_element(),
            );
        }
        card(theme).children(rows)
    }

    fn render_machine_grid(&self, theme: &Theme, s: &Snapshot, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let machines: Vec<&Machine> = Self::machine_order(s, cx);
        let cols = (((width + GAP) / (CARD_MIN_WIDTH + GAP)).floor() as usize).clamp(1, 3);
        let card_width = ((width - GAP * (cols as f32 - 1.)) / cols as f32).floor();
        // Explicit rows rather than flex-wrap, so the section's height is always right.
        let cards: Vec<AnyElement> = machines.iter().map(|m| self.machine_card(theme, s, m, card_width, cx)).collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut iter = cards.into_iter().peekable();
        while iter.peek().is_some() {
            let row: Vec<AnyElement> = iter.by_ref().take(cols).collect();
            rows.push(div().flex().gap(px(GAP)).children(row).into_any_element());
        }
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(rows)
            .when(machines.is_empty(), |d| {
                d.child(card(theme).w_full().child(kit::empty_state(theme, "server", "No machines yet. Add one to run agents, see its desktop or host runners.")))
            })
    }

    /// A machine and what's on it right now: its agents, desktop and runners.
    fn machine_card(&self, theme: &Theme, s: &Snapshot, m: &Machine, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let id = m.id.clone();
        let inner = width - 2. - 32.;
        let (from, to) = format::machine_tile(m);
        let (subtitle, tone) = format::machine_subtitle(m);
        let offline = m.is_down();
        let desktop = cx.global::<super::theme::Appearance>().desktops.contains(&m.id);

        // What's running: its agents (working ones first), its desktop, its runners.
        let mut now: Vec<AnyElement> = Vec::new();
        if !offline {
            let mut sessions: Vec<&SessionInfo> = s.sessions.iter().filter(|x| x.machine_id == m.id).collect();
            // The most urgent first: needs you, working, done.
            sessions.sort_by_key(|x| (std::cmp::Reverse(x.mark()), std::cmp::Reverse(x.created_at)));
            let others = usize::from(desktop) + usize::from(!m.runner_ids.is_empty());
            let room = NOW_ROWS.saturating_sub(others).max(1);
            let extra = sessions.len().saturating_sub(room);
            for x in sessions.iter().take(if extra > 0 { room - 1 } else { room }) {
                let (glyph, (gf, gt)) = kit::agent_look(&x.agent);
                let (state, color) = match x.mark() {
                    _ if x.status == "exited" => ("Exited", theme.text_placeholder),
                    Mark::Working => ("Working…", theme.text_accent),
                    m @ (Mark::NeedsYou | Mark::Done) => (m.label(), super::sessions::mark_color(theme, m)),
                    _ => ("Idle", theme.text_placeholder),
                };
                now.push(now_row(theme, kit::tile(glyph, gf, gt, 18.).into_any_element(), x.title.clone(), state, color, inner));
            }
            if extra > 0 {
                now.push(now_row(theme, kit::color_tile("square-terminal", 18.).into_any_element(), format!("{} more sessions", extra + 1), "", theme.text_placeholder, inner));
            }
            if desktop {
                now.push(now_row(theme, kit::tile("monitor", from, to, 18.).into_any_element(), "Desktop".into(), "Open", theme.text_placeholder, inner));
            }
            if !m.runner_ids.is_empty() {
                let sum = &m.summary;
                let label = if sum.total == 1 { "1 runner".to_string() } else { format!("{} runners", sum.total) };
                let (state, color) = if sum.working > 0 {
                    (format!("{} busy", sum.working), theme.text_accent)
                } else if sum.offline > 0 {
                    (format!("{} stopped", sum.offline), theme.warning)
                } else {
                    ("Idle".to_string(), theme.text_placeholder)
                };
                let (rf, rt) = kit::tiles::JOBS;
                now.push(now_row_owned(theme, kit::tile("workflow", rf, rt, 18.).into_any_element(), label, state, color, inner));
            }
        }
        // The subtitle already says it can't be reached: this line says why.
        let empty_line = if offline {
            Some(match &m.unreachable {
                _ if m.is_disconnected() => "Connect to it from its page to see what's running.".into(),
                Some(u) if u.kind == "offline" => match u.last_seen_at {
                    Some(t) => format!("Asleep or off the network. Last seen {}.", format::ago(Some(t))),
                    None => "Asleep or off the network.".into(),
                },
                Some(u) if !u.detail.is_empty() => u.detail.clone(),
                Some(u) => u.title.clone(),
                None => "Can't connect.".into(),
            })
        } else if now.is_empty() {
            Some(if m.agents.is_empty() { "Nothing running.".to_string() } else { "Nothing running. Start an agent here.".to_string() })
        } else {
            None
        };

        // Its resources, in one line.
        let p = m.probe.as_ref().filter(|p| p.ok && !offline);
        let footer: AnyElement = match p {
            Some(p) => {
                let cpu = p.cpu_pct.map(|v| v as f32 / 100.);
                let mem = format::mem_fraction(m);
                let disk_free = p.disk_free.map(|f| format!("{} free", format::bytes(f)));
                div()
                    .flex()
                    .gap(px(14.))
                    .child(mini_stat(theme, "CPU", cpu.map(|f| format!("{:.0}%", f * 100.)), cpu, theme.accent))
                    .child(mini_stat(theme, "Memory", mem.map(|f| format!("{:.0}%", f * 100.)), mem, theme.accent))
                    .child(mini_stat(theme, "Disk", disk_free, format::disk_used_fraction(m), if format::disk_low(m) { theme.error } else { theme.accent }))
                    .into_any_element()
            }
            None => div()
                .text_size(px(11.5))
                .text_color(theme.text_placeholder)
                .child(m.probe.as_ref().and_then(|p| p.uptime_sec).filter(|_| !offline).map(|u| format!("Up {}", format::uptime(u))).unwrap_or_default())
                .into_any_element(),
        };

        let status = match (m.checking, m.cloud.as_ref()) {
            (true, _) => kit::spinner(SharedString::from(format!("mcard-spin-{}", m.id)), 12., theme.text_muted).into_any_element(),
            (false, Some(c)) if m.status == "online" => div().font_family(mono_font()).text_size(px(11.5)).text_color(theme.text_muted).child(format!("${:.3}/h", c.price_hourly)).into_any_element(),
            _ => div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(11.5))
                .text_color(theme.text_muted)
                .child(kit::dot(theme.machine_status(m), 7.))
                .child(status_word(m))
                .into_any_element(),
        };

        div()
            .id(SharedString::from(format!("mcard-{}", m.id)))
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .rounded(crate::ui::kit::corner(14.))
            .border_1()
            .border_color(theme.border_variant)
            .bg(theme.surface)
            .cursor_pointer()
            .hover(|st| st.border_color(theme.accent.opacity(0.55)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(div().when(offline, |d| d.opacity(0.55)).child(kit::tile(format::machine_icon(m), from, to, 36.)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .child(div().w(px(inner - 48. - 90.)).truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(m.name.clone()))
                            .child(
                                div()
                                    .w(px(inner - 48. - 90.))
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(if tone == "error" { theme.error } else { theme.text_placeholder })
                                    .child(subtitle),
                            ),
                    )
                    .child(status),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_h(px(NOW_ROW_H * NOW_ROWS as f32))
                    .children(now)
                    .children(empty_line.map(|t| div().pt(px(4.)).text_size(px(12.)).text_color(theme.text_placeholder).child(t))),
            )
            .child(div().pt(px(10.)).border_t_1().border_color(theme.border_variant).child(footer))
            .on_mouse_down(gpui::MouseButton::Right, {
                let mid = m.id.clone();
                super::menu::on_right_click(move || super::menu::MenuTarget::Machine(mid.clone()), cx)
            })
            .on_click(cx.listener(move |this, _, window, cx| this.navigate(Route::Machine(id.clone()), window, cx)))
            .into_any_element()
    }

    /// Every agent session, across the machines: needing you first, then working, then done.
    fn render_agents(&self, theme: &Theme, s: &Snapshot, cx: &mut Context<Self>) -> impl IntoElement {
        let mut sessions: Vec<&SessionInfo> = s.sessions.iter().collect();
        sessions.sort_by_key(|x| (std::cmp::Reverse(x.mark()), x.status == "exited", std::cmp::Reverse(x.created_at)));
        let content = if sessions.is_empty() {
            card(theme).child(kit::empty_state(theme, "square-terminal", "No agents running. Start Claude Code, Codex or a shell on any machine.")).into_any_element()
        } else {
            card(theme).children(sessions.iter().enumerate().map(|(i, x)| self.machine_session_row(theme, x, i, true, cx))).into_any_element()
        };
        div().flex().flex_col().gap(px(10.)).child(section_title(theme, "Agents", Some(sessions.len()))).child(content)
    }

    /// How busy the runners have been over the last few minutes.
    fn pulse_card(&self, theme: &Theme, s: &Snapshot) -> impl IntoElement {
        let c = &s.counts;
        let online = c.working + c.idle;
        let pct = if online == 0 { 0.0 } else { c.working as f32 / online as f32 };
        let samples: Vec<_> = self.pulse.iter().copied().collect();
        let slots = 64usize;
        let pad = slots.saturating_sub(samples.len());
        let bars: Vec<AnyElement> = (0..slots)
            .map(|i| {
                let sample = (i >= pad).then(|| samples[i - pad]);
                let frac = sample.map(|p| if p.online == 0 { 0.0 } else { p.working as f32 / p.online as f32 }).unwrap_or(0.0);
                let last = i + 1 == slots;
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .when_some(sample, |d, _| {
                        d.child(
                            div()
                                .w_full()
                                .rounded(crate::ui::kit::corner(2.))
                                .h(relative(frac.max(0.04)))
                                .bg(if last { theme.accent } else { theme.accent.opacity(0.45) }),
                        )
                    })
                    .when(sample.is_none(), |d| d.child(div().w_full().h(px(2.)).rounded(crate::ui::kit::corner(1.)).bg(theme.track)))
                    .into_any_element()
            })
            .collect();
        let busy = if c.runners == 0 { "No runners yet".to_string() } else { format!("{} of {} online runners busy", c.working, online) };
        let stuck = s.jobs.queued.iter().filter(|j| j.matching_online == 0).count();
        let queue = match (c.queued, stuck) {
            (0, _) => "Nothing queued".to_string(),
            (q, 0) => format!("{q} queued"),
            (q, n) => format!("{q} queued, {n} with no runner that fits"),
        };
        card(theme)
            .flex_row()
            .gap(px(24.))
            .p(px(18.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(230.))
                    .flex_none()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .text_color(theme.text_muted)
                            .child(kit::color_icon(theme, "gauge", 13., theme.text_accent))
                            .child("Runners busy"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(4.))
                            .child(div().font_family(mono_font()).text_size(px(34.)).line_height(px(38.)).font_weight(FontWeight::MEDIUM).child(format!("{:.0}", pct * 100.)))
                            .child(div().pb(px(5.)).font_family(mono_font()).text_size(px(16.)).text_color(theme.text_muted).child("%")),
                    )
                    .child(div().text_size(px(12.5)).text_color(theme.text_muted).child(busy))
                    .child(div().text_size(px(11.5)).text_color(if stuck > 0 { theme.warning } else { theme.text_placeholder }).child(queue)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(8.))
                    .child(div().flex().items_end().gap(px(3.)).h(px(76.)).children(bars))
                    .child(div().flex().justify_between().text_size(px(11.)).text_color(theme.text_placeholder).child("the last few minutes").child("now")),
            )
    }

    /// The queue, `width` wide (its rows' text needs to know).
    pub(super) fn render_queued(&self, theme: &Theme, s: &Snapshot, prefix: &str, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<AnyElement> = s.jobs.queued.iter().enumerate().map(|(i, j)| queued_row(theme, j, i, prefix, width, j.waiting_reason(&s.runners), cx)).collect();
        let empty = if !s.github.configured && !s.demo {
            kit::empty_state(theme, "inbox", "Waiting for job data from GitHub.")
        } else {
            kit::empty_state(theme, "inbox", "No queued self-hosted jobs.")
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(section_title(theme, "Queued", Some(s.jobs.queued.len())))
            .child(card(theme).when(rows.is_empty(), |d| d.child(empty)).children(rows))
    }

    pub(super) fn render_jobs(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let s = self.snapshot.clone();
        let running: Vec<AnyElement> = s.jobs.running.iter().enumerate().map(|(i, j)| self.running_job_row(&theme, j, i, cx)).collect();
        let scanned = if s.github.scanned_repos.is_empty() {
            "No repositories scanned yet.".to_string()
        } else {
            format!("Scanning {} repos: {}", s.github.scanned_repos.len(), s.github.scanned_repos.join(", "))
        };
        page("jobs-page", &self.page_scroll)
            .child(self.pulse_card(&theme, &s))
            .child(div().text_size(px(12.)).text_color(theme.text_placeholder).child(scanned))
            .when(!s.github.configured && !s.demo, |d| {
                d.child(callout(
                    &theme,
                    "warning",
                    "Jobs come from GitHub",
                    "Add your organization or repositories in Settings to see what's queued and running.".into(),
                    Some(
                        Button::new("jobs-settings", "Open settings")
                            .style(ButtonStyle::Primary)
                            .on_click(cx.listener(|this, _, window, cx| this.open_settings_tab(super::settings::SettingsTab::GitHub, window, cx)))
                            .into_any_element(),
                    ),
                ))
            })
            .child(self.render_queued(&theme, &s, "jobs-q", self.content_width, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(section_title(&theme, "Running", Some(s.jobs.running.len())))
                    .child(card(&theme).when(running.is_empty(), |d| d.child(kit::empty_state(&theme, "circle", "Nothing is running."))).children(running)),
            )
    }

    fn running_job_row(&self, theme: &Theme, j: &Job, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let url = j.url.clone();
        let job_id = j.id;
        let runner = j.runner_id.clone();
        div()
            .id(("running-job", i))
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(14.))
            .py(px(10.))
            .when(i > 0, |d| d.border_t_1().border_color(theme.border_variant))
            .child(div().flex_none().w(px(3.)).h(px(26.)).rounded_full().bg(theme.accent))
            .child(job_title(theme, j, None))
            .child(
                div()
                    .id(("running-job-runner", i))
                    .w(px(150.))
                    .flex_none()
                    .truncate()
                    .font_family(mono_font())
                    .text_size(px(12.))
                    .text_color(theme.text_accent)
                    .when(runner.is_some(), |d| d.cursor_pointer())
                    .child(j.runner_name.clone().unwrap_or_else(|| "—".into()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(r) = &runner {
                            this.navigate(Route::Runner(r.clone()), window, cx)
                        }
                    })),
            )
            .child(
                div()
                    .w(px(80.))
                    .flex_none()
                    .font_family(mono_font())
                    .text_size(px(12.))
                    .text_color(theme.text_muted)
                    .child(format::elapsed(j.started_at.unwrap_or(j.created_at))),
            )
            .child(Button::icon_only(("running-job-open", i), "external-link").tooltip("Open on GitHub").on_click(move |_, _, cx| cx.open_url(&url)))
            .child(Button::icon_only(("running-job-more", i), "ellipsis").tooltip("More").on_click(job_menu(job_id, cx)))
            .on_mouse_down(gpui::MouseButton::Right, super::menu::on_right_click(move || super::menu::MenuTarget::Job(job_id), cx))
            .into_any_element()
    }
}

/// A message with a tinted background: attention items, warnings, errors.
pub(super) fn callout(theme: &Theme, level: &str, title: impl Into<SharedString>, detail: String, action: Option<AnyElement>) -> impl IntoElement {
    let color = theme.level(level);
    let icon_name = match level {
        "error" => "circle-x",
        "warning" => "triangle-alert",
        _ => "info",
    };
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .pl(px(12.))
        .pr(px(12.))
        .py(px(10.))
        .rounded(crate::ui::kit::corner(10.))
        .border_1()
        .border_color(theme.border_variant)
        .bg(theme.surface)
        .child(
            div()
                .flex_none()
                .size(px(28.))
                .rounded(crate::ui::kit::corner(7.))
                .bg(color.opacity(0.16))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(icon_name, 14., color)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.))
                .gap(px(2.))
                .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(title.into()))
                .when(!detail.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(theme.text_muted).child(detail))),
        )
        .children(action)
}

/// One line of a machine card's "what's running" list: a glyph, what it is, its state.
fn now_row(theme: &Theme, glyph: AnyElement, text: String, state: &'static str, color: Hsla, width: f32) -> AnyElement {
    now_row_owned(theme, glyph, text, state.to_string(), color, width)
}

fn now_row_owned(theme: &Theme, glyph: AnyElement, text: String, state: String, color: Hsla, width: f32) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(9.))
        .h(px(NOW_ROW_H))
        .child(glyph)
        .child(div().w(px((width - 18. - 9. * 2. - 104.).max(40.))).truncate().text_size(px(12.5)).text_color(theme.text).child(text))
        .child(div().flex_1().flex().justify_end().whitespace_nowrap().text_size(px(11.5)).text_color(color).child(state))
        .into_any_element()
}

/// A resource in a machine card's footer: its name and value over a thin bar.
fn mini_stat(theme: &Theme, label: &'static str, value: Option<String>, fraction: Option<f32>, color: Hsla) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(5.))
        .child(
            div()
                .flex()
                .justify_between()
                .gap(px(4.))
                .text_size(px(11.))
                .child(div().text_color(theme.text_placeholder).child(label))
                .child(div().font_family(mono_font()).whitespace_nowrap().text_color(theme.text_muted).child(value.unwrap_or_else(|| "—".into()))),
        )
        .child(meter(theme, fraction.unwrap_or(0.), color))
}

fn status_word(m: &Machine) -> &'static str {
    match m.status.as_str() {
        "online" => "online",
        "offline" if format::is_powered_off(m) => "powered off",
        "offline" if format::is_stopped(m) => "stopped",
        "offline" if m.unreachable.as_ref().is_some_and(|u| u.kind == "installing") => "installing",
        "offline" if format::is_just_offline(m) => "offline",
        "offline" => "can't connect",
        "manual" => "no host",
        "disconnected" => "disconnected",
        _ => "unchecked",
    }
}

fn queued_row(theme: &Theme, j: &Job, i: usize, prefix: &str, width: f32, reason: String, cx: &mut Context<Root>) -> AnyElement {
    let url = j.url.clone();
    let id = j.id;
    let stuck = j.matching_online == 0;
    // The row's chrome: border, padding, the bar, gaps, the wait column and the buttons.
    let title_w = (width - 2. - 28. - 3. - 4. * 12. - 190. - 26. - 26. - if stuck { 112. } else { 0. }).max(80.);
    div()
        .id(SharedString::from(format!("{prefix}-{i}")))
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(14.))
        .py(px(10.))
        .when(i > 0, |d| d.border_t_1().border_color(theme.border_variant))
        .on_mouse_down(gpui::MouseButton::Right, super::menu::on_right_click(move || super::menu::MenuTarget::Job(id), cx))
        .child(div().flex_none().w(px(3.)).h(px(26.)).rounded_full().bg(if stuck { theme.warning } else { theme.track }))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.))
                .gap(px(6.))
                .child(job_title(theme, j, Some(title_w)))
                .child(div().flex().flex_wrap().gap(px(4.)).children(j.labels.iter().map(|l| chip(theme, l.clone())))),
        )
        .child(
            div()
                .w(px(190.))
                .flex_none()
                .flex()
                .flex_col()
                .items_end()
                .child(div().font_family(mono_font()).text_size(px(12.)).text_color(theme.text_muted).child(format!("waiting {}", format::elapsed(j.created_at))))
                .child(div().text_size(px(11.)).text_color(if stuck { theme.warning } else { theme.text_placeholder }).child(reason)),
        )
        // Nothing can take it: the fix, one click away (pick the machine in the menu).
        .when(stuck, |d| {
            d.child(Button::new(SharedString::from(format!("{prefix}-add-{i}")), "Add runner").icon("plus").on_click(job_menu(id, cx)))
        })
        .child(
            Button::icon_only(SharedString::from(format!("{prefix}-open-{i}")), "external-link")
                .tooltip("Open on GitHub")
                .on_click(move |_, _, cx| cx.open_url(&url)),
        )
        .child(Button::icon_only(SharedString::from(format!("{prefix}-more-{i}")), "ellipsis").tooltip("More").on_click(job_menu(id, cx)))
        .into_any_element()
}

/// Opens a job's menu where the pointer is (for its buttons).
fn job_menu(id: u64, cx: &mut Context<Root>) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(move |this, _, window, cx| this.open_menu(super::menu::MenuTarget::Job(id), window.mouse_position(), cx))
}

/// The job's name, then where it's from. `width`: GPUI 0.2 only ellipsizes
/// text whose width it knows before layout, which a row inside a column doesn't.
fn job_title(theme: &Theme, j: &Job, width: Option<f32>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .child(div().when_some(width, |d, w| d.w(px(w))).truncate().text_size(px(13.)).child(j.name.clone()))
        .child(div().when_some(width, |d, w| d.w(px(w))).truncate().text_size(px(11.5)).text_color(theme.text_placeholder).child(format!(
            "{} · {}{}",
            j.repo,
            j.workflow,
            j.branch.as_ref().map(|b| format!(" · {b}")).unwrap_or_default()
        )))
}

/// Shown on the machine cards below the heads-up, so not repeated in it.
fn on_cards(a: &crate::fleet::model::Attention) -> bool {
    a.id == "unreachable"
}
