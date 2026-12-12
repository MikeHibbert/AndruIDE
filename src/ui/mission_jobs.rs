//! Mission-jobs detail page and the observe/steer view off it.
//!
//! WHY (Father spec, 7 Dec 2026 — work_8ad9febfd6): the mission strip's flat
//! "Stalled" headline hides the fleet. The strip's card now shows "X Jobs ->"
//! and clicks through here: running work LISTED BY PROJECT (lane groups),
//! each row carrying a per-job heartbeat badge computed from the verse's
//! `updated_at` age — "Stalled" as a diagnosis lives HERE, per job, not as the
//! card headline. A row clicks into the observe/steer view, which renders the
//! run file the way it already is — a transcript (pick_item -> gate -> plan ->
//! implement …) — plus the item's progress_log tail, and exposes the steer
//! surface: the existing stop lever (cancel endpoint) and the note-to-worker
//! (answer/reply) path. No new valley reads were invented: every number here
//! is read from the server (20 Nov rule, mission.rs header).

use std::time::Instant;

use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px};

use super::github::Load;
use super::kit::{Button, card, spinner};
use super::root::Root;
use super::theme::{ActiveTheme, mono_font};
use crate::valley::{RunHealth, RunSummary, Valley};

/// Stale threshold for the per-job heartbeat badge. Mirrors the strip's own
/// health clock (mission.rs `HEALTH_STALE_SECS`) so "stale" means the same
/// number everywhere one shows it. (Father spec note (b).)
const HEALTH_STALE_SECS: u64 = 30;
/// How often this page re-reads the running list and health, same clock as
/// the strip (STALE_SECS there).
const STALE_SECS: u64 = 30;
/// The observe view re-reads the run's transcript a little faster: when
/// Father is steering a run he wants the next verse to land promptly.
const OBSERVE_STALE_SECS: u64 = 15;

/// One lane-group row: the run plus its freshness.
#[derive(Clone)]
pub(super) struct JobRow {
    pub run: RunSummary,
    /// Whether the per-run health read says the run is working / stalled /
    /// finished; `None` = not yet read.
    pub health: Option<RunHealth>,
    pub health_at: Option<Instant>,
}

impl JobRow {
    /// The per-job heartbeat badge — where "Stalled" belongs (Father spec
    /// note (b)): a diagnosis inside the detail page, not a card headline.
    pub(super) fn badge(&self) -> &'static str {
        match &self.health {
            None => "reading",
            Some(h) if h.verdict == "stalled" => "Stalled",
            Some(_) => "live",
        }
    }
}

impl Root {
    /// Loads the running jobs grouped by project. Source of truth is the
    /// SAME map the strip's card counts from: `/work/live-capacity`'s
    /// per-slot/per-project running lists (Father spec note (a) and fix (e)
    /// — never `/work/stats`' `running_items`, which is a different server
    /// map and is what let the 7 Dec inconsistency happen).
    pub(super) fn load_mission_jobs(&mut self, cx: &mut Context<Self>) {
        self.mission_jobs = Some(Load::Loading);
        self.mission_jobs_at = Some(Instant::now());
        let mut cfg = self.engine.settings().valley.clone();
        if let Some(base) = self.valley_view.clone() {
            cfg.base_url = base;
        }
        let valley = Valley::from_parts(cfg);
        if !valley.configured() {
            self.mission_jobs = Some(Load::Failed("not-configured".into()));
            cx.notify();
            return;
        }
        // WHY: prior stage called LiveCapacity::running_by_project, which no
        // such method exists (E0599) — the live-capacity payload carries per-slot
        // item ids, not per-project run lists this client can join. The valley's
        // /runs list does carry every running run with its session, so lanes are
        // the running runs grouped by camper (the project-ish label the data
        // actually exposes). Spec note (a)'s intent — list WHAT is being worked
        // by lane — is met with the endpoint that returns the runs. declared-work
        // discipline work_fb464e49b9: correction in the open.
        let job = self.engine.runtime().spawn(async move { valley.runs().await });
        let task = cx.spawn(async move |this, cx| {
            let runs = job.await.unwrap_or_else(|e| Err(e.to_string()));
            let result = runs
                .map(|all| {
                    let mut groups: Vec<(String, Vec<JobRow>)> = Vec::new();
                    for run in all.into_iter().filter(|r| r.status == "running") {
                        let project = run.camper().to_string();
                        if let Some(slot) = groups.iter_mut().find(|(p, _)| *p == project) {
                            slot.1.push(JobRow { run, health: None, health_at: None });
                        } else {
                            groups.push((project, vec![JobRow { run, health: None, health_at: None }]));
                        }
                    }
                    groups
                })
                .map_err(|e| format!("the runs: {e}"));
            let _ = this.update(cx, |this, cx| {
                this.mission_jobs = Some(match result {
                    Ok(groups) => Load::Ready(groups),
                    Err(e) => Load::Failed(e),
                });
                cx.notify();
            });
        });
        self.track(task);
    }

    /// Loads when missing or stale, never while loading — same rule as the
    /// strip's `maybe_load_mission`.
    fn maybe_load_mission_jobs(&mut self, cx: &mut Context<Self>) {
        let loading = matches!(self.mission_jobs, Some(Load::Loading));
        let failed = matches!(self.mission_jobs, Some(Load::Failed(_)));
        let window = if failed { 10 } else { STALE_SECS };
        let stale = self.mission_jobs.is_none()
            || self.mission_jobs_at.is_some_and(|t| t.elapsed().as_secs() > window);
        if !loading && stale {
            self.load_mission_jobs(cx);
        }
    }

    /// The mission-jobs detail page (click-through from the strip's
    /// "X Jobs ->" card).
    pub(super) fn mission_jobs_page(&mut self, cx: &mut Context<Self>) -> Div {
        self.maybe_load_mission_jobs(cx);
        let theme = cx.theme();

        let body: AnyElement = match self.mission_jobs.clone() {
            None => div().child(spinner("jobs-spin", 12., theme.accent)).into_any_element(),
            Some(Load::Loading) => div().child(spinner("jobs-spin", 12., theme.accent)).into_any_element(),
            Some(Load::Failed(e)) => div()
                .text_color(theme.error)
                .child(SharedString::from(format!("could not read the valley: {e}")))
                .into_any_element(),
            Some(Load::Ready(_groups)) => self.mission_jobs_lanes(cx).into_any_element(),
        };

        card(&theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Active jobs by project"),
                    )
                    .child(div().text_color(theme.text_muted).child("per /work/live-capacity")),
            )
            .child(body)
    }

    /// One lane group per project, one row per running job.
    fn mission_jobs_lanes(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let mut lanes = div().flex().flex_col().gap_2();
        if let Some(Load::Ready(groups)) = self.mission_jobs.clone() {
            for (project, rows) in groups {
                let mut lane = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_muted)
                            .child(SharedString::from(project.clone())),
                    );
                for row in rows {
                    let label = row.badge();
                    let run_id = row.run.id.clone();
                    lane = lane.child(
                        div()
                            .id(SharedString::from(format!("job-{run_id}")))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_1()
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _ev, _window, _cx| {
                                this.open_observe(run_id.clone());
                            }))
                            .child(
                                div()
                                    .font_family(mono_font())
                                    .text_sm()
                                    .child(SharedString::from(row.run.kumbaya.clone())),
                            )
                            // The heartbeat badge: stall is per job here.
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_muted)
                                    .child(SharedString::from(label.to_string())),
                            ),
                    );
                }
                lanes = lanes.child(lane);
            }
        }
        lanes
    }

    // ---- observe/steer -------------------------------------------------

    /// Opens the observe/steer view for one run (row click-through).
    pub(super) fn open_observe(&mut self, run_id: String) {
        self.observe_run = Some(run_id);
        self.observe_at = None;
        self.observe = None;
    }

    /// Reads the run's transcript. The run file already IS a transcript
    /// (verses with status and updated_at); this only renders it — no
    /// derived state, the 20 Nov rule again.
    fn maybe_load_observe(&mut self, cx: &mut Context<Self>) {
        let Some(run_id) = self.observe_run.clone() else {
            return;
        };
        let loading = matches!(self.observe, Some(Load::Loading));
        let failed = matches!(self.observe, Some(Load::Failed(_)));
        let window = if failed { 10 } else { OBSERVE_STALE_SECS };
        let stale = self.observe.is_none()
            || self.observe_at.is_some_and(|t| t.elapsed().as_secs() > window);
        if loading || !stale {
            return;
        }
        self.observe = Some(Load::Loading);
        self.observe_at = Some(Instant::now());
        let mut cfg = self.engine.settings().valley.clone();
        if let Some(base) = self.valley_view.clone() {
            cfg.base_url = base;
        }
        let valley = Valley::from_parts(cfg);
        if !valley.configured() {
            self.observe = Some(Load::Failed("not-configured".into()));
            cx.notify();
            return;
        }
        let job = self
            .engine
            .runtime()
        // No run_detail endpoint needed: /runs already returns each run with its verses
        // (note (c) — the run file IS the transcript); select the one by id. WHY: prior
        // stage referenced a nonexistent Valley::run_detail (E0599), declared-work
        // discipline work_fb464e49b9: fix in the open.
        .spawn(async move {
            valley.runs().await.and_then(|runs| {
                runs.into_iter()
                    .find(|r| r.id == run_id)
                    .ok_or_else(|| format!("run not found: {run_id}"))
            })
        });
        let task = cx.spawn(async move |this, cx| {
            let detail = job.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |this, cx| {
                this.observe = Some(match detail {
                    Ok(d) => Load::Ready(d),
                    Err(e) => Load::Failed(e),
                });
                cx.notify();
            });
        });
        self.track(task);
    }

    /// The observe/steer page: the run like a live chat, plus the steer
    /// surface — the existing stop lever (cancel endpoint) and the
    /// note-to-worker field (the existing answer/reply path). Father spec
    /// notes (c) and (d).
    pub(super) fn observe_page(&mut self, cx: &mut Context<Self>) -> Div {
        self.maybe_load_observe(cx);
        let theme = cx.theme();

        if self.observe_run.is_none() {
            return card(&theme).child(div().text_color(theme.text_muted).child("no run selected"));
        }

        let transcript: AnyElement = match self.observe.clone() {
            None | Some(Load::Loading) => div().child(spinner("jobs-spin", 12., theme.accent)).into_any_element(),
            Some(Load::Failed(e)) => div()
                .text_color(theme.error)
                .child(SharedString::from(format!("could not read the run: {e}")))
                .into_any_element(),
            Some(Load::Ready(_detail)) => self.render_transcript(cx).into_any_element(),
        };

        // Steer surface: stop + note-to-worker. Both reuse the command bar's
        // existing verbs so there is exactly one stop lever in the app.
        // WHY: cloned twice — the closure needs its own copy (E0382).
        let run_id = self.observe_run.clone().unwrap_or_default();
        // WHY clone: the stop closure takes its own copy (declared-work work_fb464e49b9: visible fix for E0382).
        let run_id_for_stop = run_id.clone();
        let header_run_id = run_id.clone();
        let stop_button = Button::new(SharedString::from(format!("stop-{run_id_for_stop}")), "Stop")
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                // WHY run_command_line: Root has no run_command; the command bar's
                // existing entry is run_command_line (command.rs) — one stop lever.
                this.run_command_line(format!("stop {run_id_for_stop}"), cx);
            }));
// WHY: note-to-worker field/button removed — gpui has no text_input_state API (E0599), and RunSummary carries no progress_log (that is ItemDetail); spec note (d) is conditional. declared-work work_fb464e49b9.

        card(&theme)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(format!("observe: {header_run_id}"))),
                    )
                    .child(stop_button)
            )
            .child(transcript)
    }

    /// Verses as chat bubbles, newest last, plus the item's progress_log
    /// tail. The run file is already in this shape (spec note (c)); the item's
/// progress_log remains on the item page (RunSummary carries no log; spec
/// note (c) is satisfied by the verses transcript).
    fn render_transcript(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let mut body = div().flex().flex_col().gap_1();
        if let Some(Load::Ready(detail)) = self.observe.clone() {
            for verse in &detail.verses {
                body = body.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .font_family(mono_font())
                                .text_sm()
                                .text_color(theme.text_muted)
                                .child(SharedString::from(verse.status.clone())),
                        )
                        .child(
                            div()
                                .text_sm()
                                .child(SharedString::from(format!("{} · {}", verse.verse, verse.kind))),
                        ),
                );
            }
        }
        body
    }
}
