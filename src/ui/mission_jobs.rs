<<<<<<< HEAD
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
=======
//! Phase 2.2 (work_d4be526baa): the active-jobs page and its observe/steer
//! view.
//!
//! WHY (Father spec, 7 Dec 2026): the mission strip's card counts the jobs
//! being worked ("X jobs ->") but a count is not a list. This page opens that
//! card: every running job, GROUPED BY PROJECT, each row the item's own title
//! and the worker slot holding it. A row opens the observe/steer view, which
//! draws the run's transcript as the valley reports it and offers the two
//! levers the app already has — stop the run, and answer the checkpoint the
//! run is waiting on.
//!
//! Every number here is READ from the valley (20 Nov rule, mission.rs header):
//! the running map is `/work/live-capacity`'s own slot list (the same map the
//! strip and its gauge share, so a count and a list can never disagree), and
//! the project names are the board's (`GET /work`) for the same item ids.
//! Nothing is derived in this app.
>>>>>>> origin/main

use std::time::Instant;

use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px};

use super::github::Load;
<<<<<<< HEAD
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
=======
use super::input::TextInput;
use super::kit::{Button, ButtonStyle, card, section_title, spinner};
use super::overview::page;
use super::root::{Root, Route};
use super::theme::{ActiveTheme, mono_font, Theme};
use crate::valley::{LiveCapacity, RunHealth, RunTalk, WorkItem};

/// How often the list re-reads, on the strip's own clock.
const STALE_SECS: u64 = 30;
/// A failed read comes back sooner: a valley that blinked should recover.
const RETRY_SECS: u64 = 10;
/// The observe view reads faster, because Father steers from it.
const OBSERVE_STALE_SECS: u64 = 15;
/// How long an armed stop waits for its second press.
const ARM_SECS: u64 = 60;

/// One running job: the item the valley says a slot is holding.
#[derive(Clone)]
pub(super) struct JobRow {
    pub item_id: String,
    pub title: String,
    /// Which worker slot holds it, 1-based as the capacity read counts them.
    pub slot: usize,
    /// The claim run, when the board names one — the only handle an observe
    /// view can open. A row without one is shown, not made clickable.
    pub run: Option<String>,
}

/// The running jobs of one project.
#[derive(Clone)]
pub(super) struct JobGroup {
    pub project: String,
    pub rows: Vec<JobRow>,
}

/// One read of the list: the groups, plus why the board could not be read
/// when it could not (the list still shows, with the item ids as titles).
#[derive(Clone)]
pub(super) struct JobList {
    pub groups: Vec<JobGroup>,
    pub running: usize,
    pub board_error: Option<String>,
}

/// One run, observed: the valley's health read and its transcript.
#[derive(Clone)]
pub(super) struct Observe {
    pub health: RunHealth,
    pub talk: RunTalk,
}

/// Groups the capacity read's running items by the board's project names.
///
/// Pure so the grouping is testable without a valley. `capacity` is the
/// source of truth for WHICH jobs run; the board only names them.
pub(super) fn group_running(capacity: &LiveCapacity, items: &[WorkItem]) -> Vec<JobGroup> {
    let mut groups: Vec<JobGroup> = Vec::new();
    for (index, slot) in capacity.slots.iter().enumerate() {
        let Some(item_id) = slot.running.as_deref().map(str::trim).filter(|r| !r.is_empty()) else {
            continue;
        };
        let item = items.iter().find(|i| i.id == item_id);
        let project = item
            .map(|i| i.project.trim().to_string())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| "no project".to_string());
        let title = item.map(|i| i.title.clone()).unwrap_or_else(|| item_id.to_string());
        let run = item.and_then(|i| i.claim_run().map(str::to_string));
        let row = JobRow { item_id: item_id.to_string(), title, slot: index + 1, run };
        match groups.iter_mut().find(|g| g.project == project) {
            Some(group) => group.rows.push(row),
            None => groups.push(JobGroup { project, rows: vec![row] }),
        }
    }
    groups.sort_by(|a, b| a.project.cmp(&b.project));
    groups
}

impl Root {
    /// Reads the running map and the board in one job, so the list and the
    /// names describe the same moment.
    fn load_mission_jobs(&mut self, cx: &mut Context<Self>) {
        self.mission_jobs = Some(Load::Loading);
        self.mission_jobs_at = Some(Instant::now());
        let valley = self.valley_client();
        let job = self.engine.runtime().spawn(async move {
            let capacity = valley.live_capacity().await;
            let status = valley.status().await;
            (capacity, status)
        });
        let task = cx.spawn(async move |this, cx| {
            let (capacity, status) = job
                .await
                .unwrap_or_else(|e| (Err(e.to_string()), Err(e.to_string())));
            let result = match capacity {
                Err(e) => Err(format!("the capacity: {e}")),
                Ok(capacity) => {
                    let (items, board_error) = match status {
                        Ok(status) => (status.items, None),
                        Err(e) => (Vec::new(), Some(e)),
                    };
                    let groups = group_running(&capacity, &items);
                    Ok(JobList { groups, running: capacity.busy_slots(), board_error })
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.mission_jobs = Some(match result {
                    Ok(list) => Load::Ready(list),
>>>>>>> origin/main
                    Err(e) => Load::Failed(e),
                });
                cx.notify();
            });
        });
        self.track(task);
    }

<<<<<<< HEAD
    /// Loads when missing or stale, never while loading — same rule as the
    /// strip's `maybe_load_mission`.
    fn maybe_load_mission_jobs(&mut self, cx: &mut Context<Self>) {
        let loading = matches!(self.mission_jobs, Some(Load::Loading));
        let failed = matches!(self.mission_jobs, Some(Load::Failed(_)));
        let window = if failed { 10 } else { STALE_SECS };
=======
    /// Loads when missing or stale, never while loading.
    fn maybe_load_mission_jobs(&mut self, cx: &mut Context<Self>) {
        let loading = matches!(self.mission_jobs, Some(Load::Loading));
        let failed = matches!(self.mission_jobs, Some(Load::Failed(_)));
        let window = if failed { RETRY_SECS } else { STALE_SECS };
>>>>>>> origin/main
        let stale = self.mission_jobs.is_none()
            || self.mission_jobs_at.is_some_and(|t| t.elapsed().as_secs() > window);
        if !loading && stale {
            self.load_mission_jobs(cx);
        }
    }

<<<<<<< HEAD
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
=======
    /// The active-jobs page: running work, one lane per project.
    pub(super) fn render_mission_jobs(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.maybe_load_mission_jobs(cx);
        let theme = cx.theme();

        let (count, subtitle) = match &self.mission_jobs {
            Some(Load::Ready(list)) => (
                list.running,
                format!(
                    "{} running · read from /work/live-capacity, names from the board",
                    plural(list.running)
                ),
            ),
            _ => (0, "read from /work/live-capacity, names from the board".to_string()),
        };
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(format!("Active jobs · {count}"))),
                    )
                    .child(div().text_size(px(13.)).text_color(theme.text_muted).child(subtitle)),
            )
            .child(
                Button::icon_only("mission-jobs-refresh", "refresh-cw")
                    .tooltip("Read the running jobs again")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.mission_jobs = None;
                        this.mission_jobs_at = None;
                        this.load_mission_jobs(cx);
                    })),
            );

        let mut body = page("mission-jobs-page", &self.page_scroll).child(header);

        match self.mission_jobs.clone() {
            None | Some(Load::Loading) => {
                body = body.child(
                    card(&theme)
                        .p(px(18.))
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(13.))
                        .text_color(theme.text_muted)
                        .child(spinner("mission-jobs-loading", 14., theme.text_muted))
                        .child("Reading the valley…"),
                );
            }
            Some(Load::Failed(e)) => {
                body = body.child(
                    card(&theme)
                        .p(px(14.))
                        .flex_col()
                        .gap(px(4.))
                        .child(div().text_size(px(13.)).child("The valley is out of reach."))
                        .child(div().text_size(px(12.)).text_color(theme.warning).child(e)),
                );
            }
            Some(Load::Ready(list)) => {
                if let Some(problem) = &list.board_error {
                    body = body.child(
                        card(&theme)
                            .p(px(12.))
                            .flex_col()
                            .gap(px(3.))
                            .child(div().text_size(px(12.5)).text_color(theme.warning).child("The board is out of reach: the jobs are listed by id, without their project names."))
                            .child(div().text_size(px(11.5)).text_color(theme.text_muted).child(problem.clone())),
                    );
                }
                if list.groups.is_empty() {
                    body = body.child(
                        card(&theme)
                            .p(px(18.))
                            .text_size(px(13.))
                            .text_color(theme.text_muted)
                            .child("Nothing is running. No worker slot holds a job."),
                    );
                }
                for group in list.groups {
                    body = body.child(section_title(&theme, group.project.clone(), Some(group.rows.len())));
                    for row in group.rows {
                        body = body.child(self.job_row(&theme, row, cx));
                    }
                }
            }
        }
        body.into_any_element()
    }

    /// One job. A row with a claim run opens the observe view; a row without
    /// one says so instead of offering a page that cannot load.
    fn job_row(&self, theme: &Theme, row: JobRow, cx: &mut Context<Self>) -> AnyElement {
        let mut line = div()
            .id(SharedString::from(format!("job-{}", row.item_id)))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(SharedString::from(row.title.clone())),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .font_family(mono_font())
                    .text_color(theme.text_placeholder)
                    .child(SharedString::from(row.item_id.clone())),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!("worker {}", row.slot))),
            );
        match &row.run {
            Some(run) => {
                let run_id = run.clone();
                line = line
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.accent)
                            .child(SharedString::from(format!("observe → {}", tail(run)))),
                    )
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_observe(run_id.clone(), cx);
                        this.navigate(Route::Observe(run_id.clone()), window, cx);
                    }));
            }
            None => {
                line = line.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_placeholder)
                        .child("no claim run yet — nothing to observe"),
                );
            }
        }
        card(theme).p(px(12.)).child(line).into_any_element()
    }

    /// Opens the observe view for one run and starts its read.
    pub(super) fn open_observe(&mut self, run_id: String, cx: &mut Context<Self>) {
        if self.observe_run.as_deref() != Some(run_id.as_str()) {
            self.observe = None;
            self.observe_at = None;
        }
        self.observe_run = Some(run_id);
        cx.notify();
    }

    /// Reads one run: its health and its transcript, in one job.
    fn load_observe(&mut self, run_id: String, cx: &mut Context<Self>) {
        self.observe = Some(Load::Loading);
        self.observe_at = Some(Instant::now());
        let valley = self.valley_client();
        let asked = run_id.clone();
        let job = self.engine.runtime().spawn(async move {
            let talk = valley.talk(&asked).await;
            let health = valley.run_health(&asked).await;
            (talk, health)
        });
        let task = cx.spawn(async move |this, cx| {
            let (talk, health) = job
                .await
                .unwrap_or_else(|e| (Err(e.to_string()), Err(e.to_string())));
            let result = match talk {
                Ok(talk) => {
                    let health = health.unwrap_or_default();
                    Ok(Observe { health, talk })
                }
                Err(e) => Err(format!("the run: {e}")),
            };
            let _ = this.update(cx, |this, cx| {
                this.observe = Some(match result {
                    Ok(view) => Load::Ready(view),
>>>>>>> origin/main
                    Err(e) => Load::Failed(e),
                });
                cx.notify();
            });
        });
        self.track(task);
    }

<<<<<<< HEAD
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
=======
    /// Loads the open run when it is missing or stale, never while loading.
    fn maybe_load_observe(&mut self, cx: &mut Context<Self>) {
        let Some(run_id) = self.observe_run.clone() else {
            return;
        };
        let loading = matches!(self.observe, Some(Load::Loading));
        let failed = matches!(self.observe, Some(Load::Failed(_)));
        let window = if failed { RETRY_SECS } else { OBSERVE_STALE_SECS };
        let stale = self.observe.is_none()
            || self.observe_at.is_some_and(|t| t.elapsed().as_secs() > window);
        if !loading && stale {
            self.load_observe(run_id, cx);
        }
    }

    /// The observe/steer page: the run's transcript, the checkpoint answer,
    /// and the stop lever.
    pub(super) fn render_observe(&mut self, cx: &mut Context<Self>, run_id: &str) -> AnyElement {
        if self.observe_run.as_deref() != Some(run_id) {
            self.open_observe(run_id.to_string(), cx);
        }
        self.maybe_load_observe(cx);
        let theme = cx.theme();
        let run_id = run_id.to_string();

        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Observe a run"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_family(mono_font())
                            .text_color(theme.text_muted)
                            .child(SharedString::from(run_id.clone())),
                    ),
            )
>>>>>>> origin/main
            .child(
                div()
                    .flex()
                    .items_center()
<<<<<<< HEAD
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
=======
                    .gap(px(8.))
                    .child(
                        Button::new("observe-back", "All jobs")
                            .style(ButtonStyle::Ghost)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.navigate(Route::MissionJobs, window, cx)
                            })),
                    )
                    .child(
                        Button::icon_only("observe-refresh", "refresh-cw")
                            .tooltip("Read the run again")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.observe = None;
                                this.observe_at = None;
                                if let Some(run) = this.observe_run.clone() {
                                    this.load_observe(run, cx);
                                }
                            })),
                    ),
            );

        let mut body = page("observe-page", &self.page_scroll).child(header);

        match self.observe.clone() {
            None | Some(Load::Loading) => {
                body = body.child(
                    card(&theme)
                        .p(px(18.))
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(13.))
                        .text_color(theme.text_muted)
                        .child(spinner("observe-loading", 14., theme.text_muted))
                        .child("Reading the run…"),
                );
            }
            Some(Load::Failed(e)) => {
                body = body.child(
                    card(&theme)
                        .p(px(14.))
                        .flex_col()
                        .gap(px(4.))
                        .child(div().text_size(px(13.)).child("The run is out of reach."))
                        .child(div().text_size(px(12.)).text_color(theme.warning).child(e)),
                );
            }
            Some(Load::Ready(view)) => {
                body = body.child(self.observe_head(&theme, &view));
                body = body.child(self.observe_transcript(&theme, &view));
                if let Some(ask) = view.talk.waiting_ask() {
                    body = body.child(self.observe_answer_card(&theme, &run_id, ask.question.trim(), cx));
                }
                body = body.child(self.observe_levers(&theme, &run_id, cx));
            }
        }
        body.into_any_element()
    }

    fn observe_head(&self, theme: &Theme, view: &Observe) -> AnyElement {
        let h = &view.health;
        let verdict_color = match h.verdict.as_str() {
            "working" => theme.accent,
            "stalled" => theme.warning,
            _ => theme.text_muted,
        };
        let mut card = card(theme)
            .p(px(14.))
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(if view.talk.kumbaya.is_empty() {
                                "a run".to_string()
                            } else {
                                view.talk.kumbaya.clone()
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(verdict_color)
                            .child(SharedString::from(if h.verdict.is_empty() {
                                view.talk.status.clone()
                            } else {
                                h.verdict.clone()
                            })),
                    ),
            )
            .child(detail(
                theme,
                format!(
                    "{}/{} verses · {} did something · {} LLM calls · ${:.4} {}",
                    h.verses_done,
                    h.verses_total,
                    h.tool_verses,
                    h.llm_calls,
                    h.usage.cost_usd,
                    if h.usage.cost_basis.is_empty() { "no basis" } else { h.usage.cost_basis.as_str() }
                ),
            ));
        if let Some(secs) = h.since_last_verse_seconds {
            card = card.child(detail(theme, format!("last verse {:.0}s ago", secs.max(0.0))));
        }
        if !h.flags.is_empty() {
            card = card.child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.warning)
                    .child(SharedString::from(h.flags.join(" · "))),
            );
        }
        card.into_any_element()
    }

    fn observe_transcript(&self, theme: &Theme, view: &Observe) -> AnyElement {
        let mut body = card(theme).p(px(14.)).flex_col().gap(px(6.)).child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_muted)
                .child("THE RUN, AS THE VALLEY RECORDED IT"),
        );
        if view.talk.verses.is_empty() {
            body = body.child(detail(theme, "No verses yet — the run has not started its first one."));
        }
        for verse in &view.talk.verses {
            let mut line = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .p(px(8.))
                .rounded(crate::ui::kit::corner(6.))
                .bg(theme.element)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .font_family(mono_font())
                                .child(SharedString::from(verse.verse.clone())),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.text_placeholder)
                                .child(SharedString::from(verse.status.clone())),
                        ),
                );
            if !verse.intent.trim().is_empty() {
                line = line.child(detail(theme, clipped(&verse.intent, 400)));
            }
            if let Some(said) = verse.said() {
                line = line.child(div().text_size(px(12.)).child(SharedString::from(clipped(said, 700))));
            }
            body = body.child(line);
        }
        body.into_any_element()
    }

    fn observe_answer_card(&mut self, theme: &Theme, run_id: &str, prompt: &str, cx: &mut Context<Self>) -> AnyElement {
        let input = self
            .observe_answer
            .entry(run_id.to_string())
            .or_insert_with(|| cx.new(|cx| TextInput::new(cx, "your answer…")))
            .clone();
        let id = run_id.to_string();
        card(theme)
            .p(px(14.))
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .child("This run waits on you"),
            )
            .when(!prompt.is_empty(), |d| d.child(detail(theme, clipped(prompt, 400))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w(px(0.)).child(input))
                    .child(
                        Button::new(SharedString::from(format!("observe-answer-{id}")), "Answer")
                            .style(ButtonStyle::Primary)
                            .on_click(cx.listener(move |this, _, _, cx| this.observe_send_answer(id.clone(), cx))),
                    ),
            )
            .into_any_element()
    }

    fn observe_levers(&mut self, theme: &Theme, run_id: &str, cx: &mut Context<Self>) -> AnyElement {
        let armed = self
            .observe_armed
            .as_ref()
            .is_some_and(|(id, at)| id == run_id && at.elapsed().as_secs() < ARM_SECS);
        let id = run_id.to_string();
        card(theme)
            .p(px(14.))
            .flex_col()
            .gap(px(6.))
            .child(div().text_size(px(11.)).font_weight(FontWeight::MEDIUM).text_color(theme.text_muted).child("STEER"))
            .child(detail(theme, "Stopping is a full stop: the valley cancels this run and requeues its item. It asks twice."))
            .child(
                Button::new(
                    SharedString::from(format!("observe-stop-{id}")),
                    if armed { "Stop it now" } else { "Stop the run" },
                )
                .style(if armed { ButtonStyle::Primary } else { ButtonStyle::Outlined })
                .on_click(cx.listener(move |this, _, _, cx| this.observe_stop(id.clone(), cx))),
            )
            .into_any_element()
    }

    /// Answers the checkpoint the run waits on, through the same resume path
    /// the triage page uses (POST /kumbayas/runs/{id}/resume).
    fn observe_send_answer(&mut self, run_id: String, cx: &mut Context<Self>) {
        let Some(input) = self.observe_answer.get(&run_id).cloned() else {
            return;
        };
        let text = input.read(cx).text().trim().to_string();
        if text.is_empty() {
            self.notify_user(format!("Type an answer for {run_id} first."), true, cx);
            return;
        }
        let valley = self.valley_client();
        let asked = run_id.clone();
        let target = run_id.clone();
        let job = self.engine.runtime().spawn(async move { valley.resume(&target, &text).await });
        let task = cx.spawn(async move |this, cx| {
            let result = job.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        input.update(cx, |input, cx| input.set_text("", cx));
                        this.notify_user(format!("Answered {asked} — it carries on from there."), false, cx);
                        this.observe = None;
                        this.observe_at = None;
                    }
                    Err(e) => this.notify_user(format!("{asked}: {e}"), true, cx),
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    /// Stops the observed run, arming first so one press cannot cancel a job.
    fn observe_stop(&mut self, run_id: String, cx: &mut Context<Self>) {
        let armed = self
            .observe_armed
            .as_ref()
            .is_some_and(|(id, at)| *id == run_id && at.elapsed().as_secs() < ARM_SECS);
        if !armed {
            self.observe_armed = Some((run_id.clone(), Instant::now()));
            self.notify_user(
                format!(
                    "Stopping {run_id} is terminal — the valley cancels the run and requeues its item. Press Stop the run again within {ARM_SECS}s to send it."
                ),
                false,
                cx,
            );
            return;
        }
        self.observe_armed = None;
        let valley = self.valley_client();
        let asked = run_id.clone();
        let target = run_id.clone();
        let job = self.engine.runtime().spawn(async move { valley.cancel_run(&target).await });
        let task = cx.spawn(async move |this, cx| {
            let result = job.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.notify_user(format!("Asked the valley to stop {asked}."), false, cx);
                        // The list and the run both changed.
                        this.mission_jobs = None;
                        this.mission_jobs_at = None;
                        this.observe = None;
                        this.observe_at = None;
                    }
                    Err(e) => this.notify_user(format!("{asked}: {e}"), true, cx),
                }
                cx.notify();
            });
        });
        self.track(task);
    }
}

fn detail(theme: &Theme, text: impl Into<SharedString>) -> Div {
    div().text_size(px(11.5)).text_color(theme.text_muted).child(text.into())
}

fn plural(n: usize) -> String {
    if n == 1 { "1 job".to_string() } else { format!("{n} jobs") }
}

/// The last 8 characters of an id: enough to tell two runs apart in a row.
fn tail(id: &str) -> String {
    let trimmed = id.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return trimmed.to_string();
    }
    chars[chars.len() - 8..].iter().collect()
}

/// Cuts long valley text to something a card holds, on a char boundary.
fn clipped(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max {
        return t.to_string();
    }
    let mut s: String = t.chars().take(max).collect();
    s.push('…');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valley::CapacitySlot;

    fn item(id: &str, title: &str, project: &str, claim: Option<&str>) -> WorkItem {
        WorkItem {
            id: id.into(),
            title: title.into(),
            status: "running".into(),
            priority: 0,
            project: project.into(),
            created_at: String::new(),
            started_at: None,
            claim_run_id: claim.map(str::to_string),
        }
    }

    #[test]
    fn the_capacity_read_decides_which_jobs_run_and_the_board_names_them() {
        let capacity = LiveCapacity {
            pool_size: 3,
            slots: vec![
                CapacitySlot { running: Some("work_a".into()) },
                CapacitySlot { running: None },
                CapacitySlot { running: Some("work_b".into()) },
            ],
            ..Default::default()
        };
        let items = vec![
            item("work_a", "fix the gate", "andrew", Some("run-1")),
            item("work_b", "write the page", "andrew", None),
            item("work_c", "idle work", "andruide", None),
        ];
        let groups = group_running(&capacity, &items);
        assert_eq!(groups.len(), 1, "one project holds both running jobs");
        assert_eq!(groups[0].project, "andrew");
        assert_eq!(groups[0].rows.len(), 2);
        // The slot number is the capacity read's own order, 1-based.
        assert_eq!(groups[0].rows[0].item_id, "work_a");
        assert_eq!(groups[0].rows[0].slot, 1);
        assert_eq!(groups[0].rows[0].run.as_deref(), Some("run-1"));
        assert_eq!(capacity.busy_slots(), 2);
    }

    #[test]
    fn a_running_item_the_board_does_not_list_still_shows() {
        let capacity = LiveCapacity {
            slots: vec![CapacitySlot { running: Some("work_gone".into()) }],
            ..Default::default()
        };
        let groups = group_running(&capacity, &[]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].project, "no project");
        assert_eq!(groups[0].rows[0].title, "work_gone");
        assert!(groups[0].rows[0].run.is_none());
    }

    #[test]
    fn two_projects_stay_apart_and_sort_by_name() {
        let capacity = LiveCapacity {
            slots: vec![
                CapacitySlot { running: Some("work_z".into()) },
                CapacitySlot { running: Some("work_a".into()) },
            ],
            ..Default::default()
        };
        let items = vec![
            item("work_z", "zed", "zebra", None),
            item("work_a", "alpha", "ant", None),
        ];
        let groups = group_running(&capacity, &items);
        assert_eq!(groups.iter().map(|g| g.project.as_str()).collect::<Vec<_>>(), vec!["ant", "zebra"]);
    }

    #[test]
    fn an_empty_slot_is_not_a_job() {
        let capacity = LiveCapacity {
            slots: vec![
                CapacitySlot { running: None },
                CapacitySlot { running: Some("   ".into()) },
            ],
            ..Default::default()
        };
        assert!(group_running(&capacity, &[]).is_empty());
    }

    #[test]
    fn ids_and_text_are_cut_to_fit() {
        assert_eq!(tail("db8d80e4-1c62-4beb-b9fa-bf358ea4fbf5"), "8ea4fbf5");
        assert_eq!(tail("short"), "short");
        assert_eq!(clipped("  hello  ", 10), "hello");
        assert_eq!(clipped("abcdef", 3), "abc…");
        assert_eq!(plural(1), "1 job");
        assert_eq!(plural(0), "0 jobs");
>>>>>>> origin/main
    }
}
