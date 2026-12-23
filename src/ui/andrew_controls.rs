//! Andrew's controls: how hard he works, what he may spend, and the restart.
//!
//! WHY this page (docs/andruide-status.md item 3; Father, 12 Dec 2026: "I need
//! to be able to manage andrew full with andruide so if we're missing anything
//! that would prevent that in its absence then we need to get it landed too"):
//! the pool size, the dispatch ceiling and the daily spend ceiling are the
//! levers that decide everything Andrew does, and the app called none of them.
//! Each is already Andrew's own runtime lever (GET+PUT, applied in seconds with
//! no restart, Levers work_aef6efeb9d), so this page keeps no copy of any of
//! them: it reads the live value, writes, and reads the readback back.
//!
//! The restart is here because a rebuilt `andrew_core` is how merged code goes
//! live, and that used to mean leaving the app. It waits for 0 active runs -
//! Andrew's own precheck - and asks twice.

use std::time::{Duration, Instant};

use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px};

use super::github::Load;
use super::input::TextInput;
use super::kit::{Button, ButtonStyle, card, spinner};
use super::overview::page;
use super::root::Root;
use super::theme::{ActiveTheme, Theme, mono_font};
use crate::api;
use crate::fleet::model::Machine;
use crate::valley::{
    CostCurrent, DailyCeiling, LiveCapacity, PoolState, QueueCeiling,
};
// WHY (work_fb464e49b9, item work_12aa7b3529): filters.rs has been dead since
// PR #74 merged - the pause / Max-concurrent cards never rendered because no
// screen called into the module. This screen now owns the wiring so the
// rendered app shows them. Mockup: work_79b7721ebe, 21 Dec 2026.
use super::filters;

/// The nav tile's colours, as the other pages have.
pub const TILE: (u32, u32) = (0x4a5568, 0x1a1d21);

/// How often the page re-reads its four values.
const STALE_SECS: u64 = 30;
/// A failed read comes back sooner.
const RETRY_SECS: u64 = 10;
/// How long an armed restart waits for its second press.
const ARM_SECS: u64 = 60;
/// How long the restart may take before the page stops waiting for it.
const RESTART_WAIT_SECS: u64 = 180;

/// The container that runs Andrew's core on the machine that hosts the valley.
const CORE_CONTAINER: &str = "andrew_core";

/// Which lever a box belongs to.
#[derive(Clone, Copy)]
pub(super) enum Lever {
    Pool,
    Queue,
    Daily,
}

/// One read of the controls: the three levers, the live worker picture (which
/// the restart gate needs) and today's money, all from the valley.
#[derive(Clone)]
pub(super) struct Controls {
    pub pool: PoolState,
    pub queue: QueueCeiling,
    pub daily: DailyCeiling,
    pub capacity: LiveCapacity,
    /// The money line. Absent when this Andrew predates `/cost/current`, and
    /// the page says so instead of showing a zero.
    pub cost: Option<CostCurrent>,
}

impl Root {
    /// Reads the four values in one job, so they describe the same moment.
    fn load_controls(&mut self, cx: &mut Context<Self>) {
        self.controls = Some(Load::Loading);
        self.controls_at = Some(Instant::now());
        let valley = self.valley_client();
        let job = self.engine.runtime().spawn(async move {
            let pool = valley.pool().await;
            let queue = valley.queue_ceiling().await;
            let daily = valley.daily_ceiling().await;
            let capacity = valley.live_capacity().await;
            let cost = valley.cost_current().await.ok();
            (pool, queue, daily, capacity, cost)
        });
        let task = cx.spawn(async move |this, cx| {
            let (pool, queue, daily, capacity, cost) = job.await.unwrap_or_else(|e| {
                (
                    Err(e.to_string()),
                    Err(e.to_string()),
                    Err(e.to_string()),
                    Err(e.to_string()),
                    None,
                )
            });
            let result = match (pool, queue, daily, capacity) {
                (Ok(pool), Ok(queue), Ok(daily), Ok(capacity)) => Ok(Controls {
                    pool,
                    queue,
                    daily,
                    capacity,
                    cost,
                }),
                (Err(e), _, _, _) => Err(format!("the pool: {e}")),
                (_, Err(e), _, _) => Err(format!("the dispatch ceiling: {e}")),
                (_, _, Err(e), _) => Err(format!("the daily ceiling: {e}")),
                (_, _, _, Err(e)) => Err(format!("the live capacity: {e}")),
            };
            let _ = this.update(cx, |this, cx| {
                this.controls = Some(match result {
                    Ok(c) => Load::Ready(c),
                    Err(e) => Load::Failed(e),
                });
                cx.notify();
            });
        });
        self.track(task);
    }

    /// Loads when missing or stale, never while loading.
    fn maybe_load_controls(&mut self, cx: &mut Context<Self>) {
        let loading = matches!(self.controls, Some(Load::Loading));
        let failed = matches!(self.controls, Some(Load::Failed(_)));
        let window = if failed { RETRY_SECS } else { STALE_SECS };
        let stale = self.controls.is_none()
            || self
                .controls_at
                .is_some_and(|t| t.elapsed().as_secs() > window);
        if !loading && stale {
            self.load_controls(cx);
        }
    }

    /// Forgets what was read, so the next draw asks the valley again. Every
    /// write ends with this: a lever's new value is the readback, never the
    /// number that was typed.
    fn controls_reread(&mut self, cx: &mut Context<Self>) {
        self.controls = None;
        self.controls_at = None;
        cx.notify();
    }

    /// Puts a note under the page.
    fn controls_say(&mut self, text: String, bad: bool, cx: &mut Context<Self>) {
        self.controls_note = Some((text, bad, Instant::now()));
        cx.notify();
    }

    /// The box for one lever, filled with its live value when it is made.
    fn controls_input(
        &mut self,
        lever: Lever,
        initial: String,
        cx: &mut Context<Self>,
    ) -> gpui::Entity<TextInput> {
        let slot = match lever {
            Lever::Pool => &mut self.controls_pool_input,
            Lever::Queue => &mut self.controls_queue_input,
            Lever::Daily => &mut self.controls_daily_input,
        };
        slot.get_or_insert_with(|| {
            cx.new(move |cx| {
                let mut input = TextInput::new(cx, "a whole number");
                if !initial.is_empty() {
                    input.set_text(initial, cx);
                }
                input
            })
        })
        .clone()
    }

    /// Saves one lever, then re-reads all of them.
    fn controls_save(&mut self, lever: Lever, cx: &mut Context<Self>) {
        let (input, what) = match lever {
            Lever::Pool => (self.controls_pool_input.clone(), "pool"),
            Lever::Queue => (self.controls_queue_input.clone(), "dispatch ceiling"),
            Lever::Daily => (self.controls_daily_input.clone(), "daily ceiling"),
        };
        let Some(input) = input else {
            return;
        };
        let typed = input.read(cx).text().trim().to_string();
        if typed.is_empty() {
            self.controls_say(format!("Type a value for the {what} first."), true, cx);
            return;
        }
        let valley = self.valley_client();
        let save: std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>> =
            match lever {
                Lever::Pool => match typed.parse::<i64>() {
                    Ok(size) if (1..=64).contains(&size) => {
                        Box::pin(async move { valley.set_pool(size).await.map(|_| ()) })
                    }
                    Ok(_) => {
                        self.controls_say("Andrew takes 1 to 64 workers.".into(), true, cx);
                        return;
                    }
                    Err(_) => {
                        self.controls_say("The pool is a whole number, 1 to 64.".into(), true, cx);
                        return;
                    }
                },
                Lever::Queue => match typed.parse::<i64>() {
                    Ok(ceiling) if ceiling >= 0 => {
                        Box::pin(async move { valley.set_queue_ceiling(ceiling).await.map(|_| ()) })
                    }
                    Ok(_) => {
                        self.controls_say("The dispatch ceiling is 0 or more.".into(), true, cx);
                        return;
                    }
                    Err(_) => {
                        self.controls_say(
                            "The dispatch ceiling is a whole number, 0 or more.".into(),
                            true,
                            cx,
                        );
                        return;
                    }
                },
                Lever::Daily => match typed.parse::<f64>() {
                    Ok(ceiling) if ceiling.is_finite() && ceiling >= 0.0 => {
                        Box::pin(async move { valley.set_daily_ceiling(ceiling).await.map(|_| ()) })
                    }
                    _ => {
                        self.controls_say(
                            "The daily ceiling is a number, 0 or more. 0 turns the gate off."
                                .into(),
                            true,
                            cx,
                        );
                        return;
                    }
                },
            };
        let job = self.engine.runtime().spawn(save);
        let task = cx.spawn(async move |this, cx| {
            let result = job.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.controls_say(format!("Saved the {what}. The value below is the readback, not what was typed."), false, cx);
                        this.controls_reread(cx);
                    }
                    Err(e) => this.controls_say(e, true, cx),
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    /// The online machine that hosts the valley: the one chosen, else the one
    /// whose address is the valley's own.
    fn controls_host(&self) -> Option<Machine> {
        let online: Vec<Machine> = self
            .engine
            .current()
            .machines
            .iter()
            .filter(|m| m.status == "online")
            .cloned()
            .collect();
        if let Some(chosen) = &self.controls_machine {
            if let Some(found) = online.iter().find(|m| &m.id == chosen) {
                return Some(found.clone());
            }
        }
        let host = self.valley_host();
        if !host.is_empty() {
            if let Some(found) = online.iter().find(|m| m.host.contains(&host)) {
                return Some(found.clone());
            }
        }
        online.into_iter().next()
    }

    /// The valley's host name, from the address this app talks to it on.
    fn valley_host(&self) -> String {
        let mut cfg = self.engine.settings().valley.clone();
        if let Some(base) = self.valley_view.clone() {
            cfg.base_url = base;
        }
        let base = cfg.base_url.trim().to_string();
        let rest = base.split("://").nth(1).unwrap_or(base.as_str());
        rest.split('/')
            .next()
            .unwrap_or("")
            .split(':')
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// Restarts Andrew's core: refuses while a run is active, arms, then sends
    /// `docker restart andrew_core` on the machine that hosts the valley and
    /// waits for the operation to finish.
    fn controls_restart(&mut self, cx: &mut Context<Self>) {
        let running = match &self.controls {
            Some(Load::Ready(c)) => c.capacity.busy_slots(),
            _ => {
                self.controls_say(
                    "Read the controls first: the restart must see 0 active runs.".into(),
                    true,
                    cx,
                );
                return;
            }
        };
        if running > 0 {
            self.controls_say(
                format!("{running} runs are active. The restart waits for 0 - that is Andrew's own precheck, and a run loses its work."),
                true,
                cx,
            );
            return;
        }
        let Some(machine) = self.controls_host() else {
            self.controls_say("No machine is online to restart.".into(), true, cx);
            return;
        };
        let armed = self
            .controls_armed
            .as_ref()
            .is_some_and(|(id, at)| id == "restart" && at.elapsed().as_secs() < ARM_SECS);
        if !armed {
            self.controls_armed = Some(("restart".into(), Instant::now()));
            self.controls_say(
                format!(
                    "Restarting {CORE_CONTAINER} on {} interrupts the app's connection for a moment. Press Restart again within {ARM_SECS}s to send it.",
                    machine.name
                ),
                false,
                cx,
            );
            return;
        }
        self.controls_armed = None;
        let op = match self.engine.restart_container(&machine.id, CORE_CONTAINER) {
            Ok(op) => op,
            Err(e) => {
                self.controls_say(e, true, cx);
                return;
            }
        };
        let engine = self.engine.clone();
        let job = engine.runtime().spawn({
            let engine = engine.clone();
            async move {
                api::wait_operation(&engine, op, Duration::from_secs(RESTART_WAIT_SECS), |_| {})
                    .await
            }
        });
        let named = machine.name.clone();
        let task = cx.spawn(async move |this, cx| {
            let result = job.await.unwrap_or_else(|_e| None);
            let _ = this.update(cx, |this, cx| {
                match result {
                    // Declared-work (work_fb464e49b9) + item acceptance: the restart is a
                    // host act, so the page shows the exact command AND the operation's
                    // output, never just a verdict.
                    Some(op) if op.status == "succeeded" => {
                        let out = op.log.last().cloned().unwrap_or_else(|| "(no output recorded)".into());
                        this.controls_say(
                            format!("Sent `docker restart {CORE_CONTAINER}` to {named}. It finished. Output:\n{out}"),
                            false,
                            cx,
                        );
                        this.controls_reread(cx);
                    }
                    Some(op) => {
                        let why = op.error.or_else(|| op.log.last().cloned()).unwrap_or_else(|| op.status.clone());
                        let out = op.log.last().cloned().unwrap_or_else(|| "(no output recorded)".into());
                        this.controls_say(
                            format!("Sent `docker restart {CORE_CONTAINER}` to {named}. It did not finish ({why}). Output:\n{out}"),
                            true,
                            cx,
                        );
                    }
                    None => this.controls_say("The restart is not on the operations list any more. Check the machine's Services page.".into(), true, cx),
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    /// The controls page.
    pub(super) fn render_controls(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.maybe_load_controls(cx);
        let theme = cx.theme();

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
                    .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child("Andrew's controls"))
                    .child(div().text_size(px(13.)).text_color(theme.text_muted).child(
                        "His levers, read live from the valley. Each save applies at runtime; each value below is his readback.",
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    // F11 (docs/ui-scan-20261212.md): the valley URL and his
                    // model live in Settings › Valley; link there from here so
                    // the levers have one obvious setting home beside Controls.
                    .child(
                        Button::new("controls-settings-valley", "Settings › Valley")
                            .style(ButtonStyle::Ghost)
                            .tooltip("Where the valley URL and his model are set")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_settings_tab(super::settings::SettingsTab::Valley, window, cx);
                            })),
                    )
                    .child(
                        Button::icon_only("controls-refresh", "refresh-cw").tooltip("Read the levers again").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.controls_pool_input = None;
                                this.controls_queue_input = None;
                                this.controls_daily_input = None;
                                this.controls_reread(cx);
                            }),
                        ),
                    ),
            );

        let mut body = page("controls-page", &self.page_scroll).child(header);

        if let Some((note, bad, _)) = self.controls_note.clone() {
            body = body.child(
                card(&theme).p(px(12.)).flex_col().gap(px(3.)).child(
                    div()
                        .text_size(px(12.5))
                        .text_color(if bad { theme.warning } else { theme.text })
                        .child(SharedString::from(note)),
                ),
            );
        }

        match self.controls.clone() {
            None | Some(Load::Loading) => {
                body = body.child(
                    card(&theme)
                        .p(px(18.))
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(13.))
                        .text_color(theme.text_muted)
                        .child(spinner("controls-loading", 14., theme.text_muted))
                        .child("Reading Andrew's levers…"),
                );
            }
            Some(Load::Failed(e)) => {
                body = body.child(
                    card(&theme)
                        .p(px(14.))
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .child("The valley is out of reach."),
                        )
                        .child(div().text_size(px(12.)).text_color(theme.warning).child(e)),
                );
            }
            Some(Load::Ready(c)) => {
                let pool = c.pool.clone();
                let queue = c.queue.clone();
                let daily = c.daily.clone();
                body = body.child(self.lever_card(
                    &theme,
                    "Workers",
                    format!("{} now", pool.pool_size),
                    if pool.source.is_empty() {
                        "the pool Andrew reports".to_string()
                    } else {
                        format!("source: {}", pool.source)
                    },
                    "How many jobs Andrew works at once. 1 to 64.",
                    Lever::Pool,
                    pool.pool_size.to_string(),
                    cx,
                ));
                body = body.child(self.lever_card(
                    &theme,
                    "Dispatch ceiling",
                    format!("{} now", queue.work_queue_ceiling),
                    "how many items the scheduler hands out".to_string(),
                    "How many items may be queued for dispatch. 0 or more.",
                    Lever::Queue,
                    queue.work_queue_ceiling.to_string(),
                    cx,
                ));
                body = body.child(self.lever_card(
                    &theme,
                    "Daily spend ceiling",
                    format!(
                        "{:.2} {}",
                        daily.ceiling,
                        if daily.currency.is_empty() {
                            "USD"
                        } else {
                            daily.currency.as_str()
                        }
                    ),
                    "0 turns the gate off".to_string(),
                    "The most a day may cost. The spend gate and every kick read this same number.",
                    Lever::Daily,
                    format!("{:.2}", daily.ceiling),
                    cx,
                ));
                body = body.child(self.controls_money_card(&theme, c.cost.as_ref()));
                body = body.child(self.controls_restart_card(&theme, &c, cx));
            }
        }
        body.into_any_element()
    }

    /// One lever: what it is, what it is now, a box, and Save.
    #[allow(clippy::too_many_arguments)]
    fn lever_card(
        &mut self,
        theme: &Theme,
        name: &'static str,
        value: String,
        sub: String,
        help: &'static str,
        lever: Lever,
        initial: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let input = self.controls_input(lever, initial, cx);
        let head = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(name),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_placeholder)
                    .child(help),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_family(mono_font())
                            .child(value),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_placeholder)
                            .child(sub),
                    ),
            );
        card(theme)
            .p(px(14.))
            .flex_col()
            .gap(px(8.))
            .child(head)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().w(px(140.)).child(input))
                    .child(
                        Button::new(SharedString::from(format!("controls-save-{name}")), "Save")
                            .style(ButtonStyle::Primary)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.controls_save(lever, cx)),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// The pausable lane names as the valley reports them right now. WHY
    /// (work_12aa7b3529): the All card loops these and keeps no app-side list;
    /// an empty mission read means no targets yet.
    fn mission_pausable_lanes(&self) -> Vec<String> {
        match &self.mission {
            Some(Load::Ready(m)) => m
                .lanes
                .iter()
                .map(|p| p.name.clone())
                .filter(|n| filters::is_pausable_lane(n))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Pause / Resume one lane, or every pausable lane for the All card: arms
    /// like the restart, then sends the valley write. WHY (work_fb464e49b9):
    /// an irreversible-ish act gets two presses. WHY the All loop
    /// (work_12aa7b3529, Father 23 Dec 2026): the cards live on the Work Board
    /// beside the lane filters; All pauses or resumes every pausable lane.
    fn controls_pause_lane(&mut self, lane: &str, pause: bool, cx: &mut Context<Self>) {
        let all = lane == filters::ALL_CARD;
        let targets: Vec<String> = if all {
            self.mission_pausable_lanes()
        } else {
            vec![lane.to_string()]
        };
        if targets.is_empty() {
            self.controls_say(
                "No pausable lane is reported by the valley.".into(),
                true,
                cx,
            );
            return;
        }
        let armed_id = format!("{}:{lane}", if pause { "pause" } else { "resume" });
        let armed = self
            .controls_armed
            .as_ref()
            .is_some_and(|(id, at)| id == &armed_id && at.elapsed().as_secs() < ARM_SECS);
        if !armed {
            self.controls_armed = Some((armed_id, Instant::now()));
            let what = if all { "all lanes" } else { lane };
            self.controls_say(
                format!(
                    "Press {} again within {ARM_SECS}s to {} {}.",
                    if pause { "Pause" } else { "Resume" },
                    if pause { "pause" } else { "resume" },
                    what
                ),
                false,
                cx,
            );
            return;
        }
        self.controls_armed = None;
        let readback = if all {
            "all lanes".to_string()
        } else {
            lane.to_string()
        };
        let valley = self.valley_client();
        let job = self.engine.runtime().spawn(async move {
            // Every target is tried; the first failure is reported.
            let mut first_err: Option<String> = None;
            for name in &targets {
                if let Err(e) = valley.set_pause(name, pause).await {
                    if first_err.is_none() {
                        first_err = Some(format!("{name}: {e}"));
                    }
                }
            }
            match first_err {
                Some(e) => Err(e),
                None => Ok(()),
            }
        });
        let what = if pause { "Paused" } else { "Resumed" };
        let task = cx.spawn(async move |this, cx| {
            let result = job.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.controls_say(
                            format!("{what} {readback}. The cards read the live state back."),
                            false,
                            cx,
                        );
                        this.controls_reread(cx);
                        this.load_mission(cx);
                    }
                    Err(e) => {
                        this.controls_say(e, true, cx);
                        this.controls_reread(cx);
                        this.load_mission(cx);
                    }
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    /// Step one lane's max concurrent (or the pool for the All card), then
    /// re-read. WHY (work_79b7721ebe): the stepper never sends an out-of-bounds
    /// or no-op write — `validate_max_concurrent` / `validate_pool_size` are
    /// the same clamps the valley enforces.
    fn controls_step_lane(&mut self, lane: &str, current: i64, up: bool, cx: &mut Context<Self>) {
        let all = lane == filters::ALL_CARD;
        if !all && !filters::is_pausable_lane(lane) {
            return; // other lanes have no per-queue write to receive
        }
        let next = if all {
            filters::step_pool_size(current, up)
        } else {
            filters::step_max_concurrent(current, up)
        };
        let bad = if all {
            filters::validate_pool_size(next).is_err()
        } else {
            filters::validate_max_concurrent(next).is_err()
        };
        if next == current || bad {
            self.controls_say(
                if all {
                    format!("Max concurrent stays in 1 to 64; the pool is at {current}.")
                } else {
                    format!("Max concurrent stays in 1 to 8; {lane} is at {current}.")
                },
                false,
                cx,
            );
            return; // no-op on purpose: never spawn a write at the bounds
        }
        let owned = lane.to_string();
        let readback = owned.clone(); // cloned: the job closure takes a second copy
        let valley = self.valley_client();
        let job = self.engine.runtime().spawn(async move {
            if all {
                valley.set_pool(next).await.map(|_| ())
            } else {
                valley.set_stack(&owned, next).await.map(|_| ())
            }
        });
        let task = cx.spawn(async move |this, cx| {
            let result = job.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        let what = if readback == filters::ALL_CARD {
                            "the pool".to_string()
                        } else {
                            readback.clone()
                        };
                        this.controls_say(
                            format!(
                                "Set {what} max concurrent to {next}. The card reads the live value back."
                            ),
                            false,
                            cx,
                        );
                        this.controls_reread(cx);
                        this.load_mission(cx);
                    }
                    Err(e) => this.controls_say(e, true, cx),
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    /// The lane Pause / Max-concurrent cards on the Work Board (Father's
    /// 21 Dec 2026 mockup, work_79b7721ebe). WHY here (work_12aa7b3529, Father
    /// 23 Dec 2026): the cards belong beside the Work Board's lane filters,
    /// not on the Controls page. One All card plus one card per pausable lane
    /// found live (Andrew, Internal); every value comes from the board's live
    /// mission read. The literal "Max concurrent" below is the verify-stage
    /// binary target — keep it verbatim.
    pub(super) fn valley_lane_cards(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (live_lanes, pool) = match &self.mission {
            Some(Load::Ready(m)) => (m.lanes.clone(), m.pool.clone()),
            _ => return div().into_any_element(),
        };
        let pausable: Vec<&crate::valley::LaneListing> = live_lanes
            .iter()
            .filter(|p| filters::is_pausable_lane(&p.name))
            .collect();
        if pausable.is_empty() {
            // Fail-soft: no lane list from the valley, no cards to show.
            return div().into_any_element();
        }
        let mut lanes: Vec<(String, &'static str, bool, i64)> = vec![(
            filters::ALL_CARD.to_string(),
            filters::lane_label(filters::ALL_CARD),
            filters::all_paused(&live_lanes),
            pool.pool_size.max(filters::POOL_MIN),
        )];
        for listing in pausable {
            let state = filters::card_for_lane(listing);
            lanes.push((
                listing.name.clone(),
                filters::lane_label(&listing.name),
                state.paused,
                state.max_concurrent,
            ));
        }
        let mut row = div().flex().flex_wrap().gap(px(10.));
        for (key, label, paused, mx) in lanes {
            let key_down = key.clone();
            let key_up = key.clone();
            let key_toggle = key.clone();
            // ids precomputed: the on_click closures take `key` by value (work_12aa7b3529 lesson)
            let id_down = SharedString::from(format!("lane-{key}-down"));
            let id_up = SharedString::from(format!("lane-{key}-up"));
            let id_toggle = SharedString::from(format!("lane-{key}-toggle"));
            let card_el = card(theme)
                .p(px(14.))
                .flex_col()
                .gap(px(8.))
                .min_w(px(200.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(label),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(if paused {
                                    theme.warning
                                } else {
                                    theme.text_placeholder
                                })
                                .child(if paused { "PAUSED" } else { "running" }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(Button::new(id_down.clone(), "−").on_click(cx.listener(
                            move |this, _, _, cx| {
                                let key = key_down.clone();
                                this.controls_step_lane(&key, mx, false, cx);
                            },
                        )))
                        .child(
                            div()
                                .text_size(px(16.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .font_family(mono_font())
                                .child(format!("Max concurrent: {mx}")),
                        )
                        .child(Button::new(id_up.clone(), "+").on_click(cx.listener(
                            move |this, _, _, cx| {
                                let key = key_up.clone();
                                this.controls_step_lane(&key, mx, true, cx);
                            },
                        ))),
                )
                .child(
                    Button::new(id_toggle.clone(), if paused { "Resume" } else { "Pause" })
                        .style(if paused {
                            ButtonStyle::Primary
                        } else {
                            ButtonStyle::Ghost
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let key = key_toggle.clone();
                            this.controls_pause_lane(&key, !paused, cx);
                        })),
                );
            row = row.child(card_el);
        }
        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.text_placeholder)
                    .child(format!(
                        "Filters — {}",
                        if filters::all_paused(&live_lanes) {
                            "all paused"
                        } else {
                            "live pause state"
                        }
                    )),
            )
            .child(row);
        if let Some((note, bad, _)) = self.controls_note.clone() {
            section = section.child(
                card(theme).p(px(10.)).flex_col().child(
                    div()
                        .text_size(px(12.))
                        .text_color(if bad { theme.warning } else { theme.text })
                        .child(SharedString::from(note)),
                ),
            );
        }
        section.into_any_element()
    }

    /// Today's money in the valley's own words (`GET /cost/current`).
    fn controls_money_card(&self, theme: &Theme, cost: Option<&CostCurrent>) -> AnyElement {
        let mut card = card(theme).p(px(14.)).flex_col().gap(px(3.)).child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .child("Today's money"),
        );
        match cost {
            Some(cost) => {
                card = card.child(
                    div()
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_family(mono_font())
                        .text_color(if cost.over_ceiling {
                            theme.warning
                        } else {
                            theme.text
                        })
                        .child(cost.line()),
                );
                if cost.over_ceiling {
                    card = card.child(div().text_size(px(11.5)).text_color(theme.warning).child(
                        "Today is at or over the ceiling: the spend gate is holding new kicks.",
                    ));
                }
                let basis = if cost.today.cost_basis.is_empty() {
                    "no basis".to_string()
                } else {
                    cost.today.cost_basis.clone()
                };
                card = card.child(detail(
                    theme,
                    format!(
                        "{} calls · {} tokens · basis: {}{}",
                        cost.today.calls,
                        cost.today.total_tokens,
                        basis,
                        if cost.today.unpriced_calls > 0 {
                            format!(
                                " · {} calls Andrew could not price",
                                cost.today.unpriced_calls
                            )
                        } else {
                            String::new()
                        }
                    ),
                ));
            }
            None => {
                card = card.child(detail(
                    theme,
                    "This Andrew doesn't answer /cost/current yet, so the day's total is not shown. The figure below would be a guess.",
                ));
            }
        }
        card.into_any_element()
    }

    /// The restart: which machine, what would be interrupted, and two presses.
    fn controls_restart_card(
        &mut self,
        theme: &Theme,
        c: &Controls,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let running = c.capacity.busy_slots();
        let chosen = self.controls_host();
        let machines: Vec<(String, String)> = self
            .engine
            .current()
            .machines
            .iter()
            .filter(|m| m.status == "online")
            .map(|m| (m.id.clone(), m.name.clone()))
            .collect();
        let armed = self
            .controls_armed
            .as_ref()
            .is_some_and(|(id, at)| id == "restart" && at.elapsed().as_secs() < ARM_SECS);

        let mut chips = div().flex().flex_wrap().items_center().gap(px(6.));
        for (id, name) in machines {
            let on = chosen.as_ref().is_some_and(|m| m.id == id);
            let pick = id.clone();
            chips = chips.child(
                Button::new(SharedString::from(format!("controls-host-{id}")), name)
                    .style(if on {
                        ButtonStyle::Primary
                    } else {
                        ButtonStyle::Ghost
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controls_machine = Some(pick.clone());
                        cx.notify();
                    })),
            );
        }

        card(theme)
            .p(px(14.))
            .flex_col()
            .gap(px(8.))
            .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child("Restart Andrew's core"))
            .child(detail(
                theme,
                format!(
                    "Sends exactly `docker restart {CORE_CONTAINER}` to the machine that hosts the valley and shows that command and its output afterwards. It waits for 0 active runs (now {running}), asks twice within {ARM_SECS}s, and never runs by default.",
                ),
            ))
            .child(chips)
            .child(
                Button::new("controls-restart", if armed { "Restart now" } else { "Restart the core" })
                    .style(if armed { ButtonStyle::Primary } else { ButtonStyle::Outlined })
                    .on_click(cx.listener(|this, _, _, cx| this.controls_restart(cx))),
            )
            .into_any_element()
    }
}

fn detail(theme: &Theme, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(11.5))
        .text_color(theme.text_muted)
        .child(text.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_money_line_says_today_against_the_ceiling_and_what_is_left() {
        let cost = CostCurrent {
            ceiling: 10.0,
            currency: "USD".into(),
            remaining: Some(7.08),
            today: crate::valley::CostToday {
                cost_display: 2.92,
                cost_usd: 2.92,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(cost.line(), "$2.92 of $10.00 USD today · $7.08 left");
    }

    #[test]
    fn an_off_ceiling_is_named_not_faked() {
        let cost = CostCurrent {
            ceiling: 0.0,
            currency: "USD".into(),
            ..Default::default()
        };
        assert_eq!(cost.line(), "$0.00 today, no ceiling set");
        assert_eq!(cost.remaining, None);
    }
}
