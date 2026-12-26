//! Andrew on the machine: his conversations beside wherever Dad opens him.
//! A list of his sessions on the right, the transcript of one on the left,
//! and a composer that talks to him through the valley's chat. (Father,
//! 13 Nov 2026: run Andrew from the machine page "like he was some kind of
//! like open code kind of user interface that you can then manage sessions
//! with and do communication with him.")


use super::scrollbar_control::{drag_offset, scrollbar_geometry};
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, Window, div, prelude::*, px, MouseDownEvent, MouseMoveEvent, MouseUpEvent, MouseButton, point};

use super::github::Load;
use super::input::TextInput;
use super::kit::{self, Button, ButtonStyle, card, section_title, spinner};
use super::overview::page_fixed;
use super::root::Root;
use super::theme::{ActiveTheme, Theme, mono_font};
use crate::valley;

impl Root {
    /// Asks the valley for Andrew's conversations (again).
    pub(super) fn load_andrew_sessions(&mut self, cx: &mut Context<Root>) {
        self.andrew_sessions = Some(Load::Loading);
        self.andrew_sessions_at = Some(std::time::Instant::now());
        let valley = valley::Valley::from_parts(self.engine.settings().valley.clone());
        if !valley.configured() {
            self.andrew_sessions = Some(Load::Failed("not-configured".to_string()));
            cx.notify();
            return;
        }
        let job = self.engine.runtime().spawn(async move { valley.sessions().await });
        let task = cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |this, cx| {
                this.andrew_sessions = Some(match result {
                    Ok(Ok(list)) => Load::Ready(list),
                    Ok(Err(e)) => Load::Failed(e),
                    Err(e) => Load::Failed(e.to_string()),
                });
                cx.notify();
            });
        });
        self.track(task);
        cx.notify();
    }

    /// Loads the conversations when the list is empty or stale (a failed
    /// ask retries sooner: the valley goes quiet under pool load).
    pub(super) fn maybe_load_andrew_sessions(&mut self, cx: &mut Context<Root>) {
        let failed = matches!(self.andrew_sessions, Some(Load::Failed(_)));
        let window = if failed { 15 } else { 60 };
        let stale = self.andrew_sessions.is_none()
            || self
                .andrew_sessions_at
                .is_some_and(|t| t.elapsed().as_secs() > window);
        if stale && !matches!(self.andrew_sessions, Some(Load::Loading)) {
            self.load_andrew_sessions(cx);
        }
    }

    /// Reads one conversation, once: renders run often; load runs once
    /// per visit (try-again and the refresh control remove the entry
    /// first, so a re-ask is always possible).
    pub(super) fn load_andrew_transcript(&mut self, key: &str, cx: &mut Context<Root>) {
        if self.andrew_talks.contains_key(key) {
            return;
        }
        self.andrew_talks
            .insert(key.to_string(), Load::Loading);
        let valley = valley::Valley::from_parts(self.engine.settings().valley.clone());
        if !valley.configured() {
            self.andrew_talks
                .insert(key.to_string(), Load::Failed("not-configured".to_string()));
            cx.notify();
            return;
        }
        let fetch = key.to_string();
        let put = key.to_string();
        let job = self
            .engine
            .runtime()
            .spawn(async move { valley.read_session(&fetch).await });
        let task = cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |this, cx| {
                this.andrew_talks.insert(
                    put,
                    match result {
                        Ok(Ok(read)) => Load::Ready(read),
                        Ok(Err(e)) => Load::Failed(e),
                        Err(e) => Load::Failed(e.to_string()),
                    },
                );
                // The freshest words are at the end: land there.
                this.andrew_talk_scroll.scroll_to_bottom();
                cx.notify();
            });
        });
        self.track(task);
        cx.notify();
    }

    /// Opens another of Andrew's conversations from the list.
    fn andrew_select(&mut self, key: String, cx: &mut Context<Root>) {
        let fresh = self
            .andrew_read
            .as_ref()
            .is_none_or(|current| current != &key);
        self.andrew_read = Some(key.clone());
        if fresh {
            // The graph card belongs to the session it ran on.
            self.andrew_graph = None;
            self.load_andrew_transcript(&key, cx);
        }
        cx.notify();
    }

    /// Sends what Dad wrote on the composer's lane (plan = conversational,
    /// execute = specialist team with a task graph — Father, 17 Nov 2026:
    /// "1st class control panel and chat agent"). While the turn runs the
    /// transcript polls live (every 3 s) so Andrew's work streams in; the
    /// cached transcript is dropped at completion so the fresh turn shows.
    fn andrew_chat_send(&mut self, key: String, cx: &mut Context<Root>) {
        self.andrew_turn(key, None, cx);
    }

    /// Stops the microphone, and sends what it heard as a spoken turn
    /// (Father, 12 Dec 2026: "we're going to need to do some stt
    /// conversion" — his desktop dictation app cannot paste into the window,
    /// so he talks to AndruIDE instead). Andrew transcribes the `wav_b64`
    /// himself; anything already typed rides along as the turn's words.
    fn andrew_mic_toggle(&mut self, key: String, cx: &mut Context<Root>) {
        if let Some(mic) = self.andrew_mic.take() {
            match mic.stop() {
                Ok(wav) => {
                    use base64::Engine as _;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(&wav);
                    self.andrew_turn(key, Some(b64), cx);
                }
                Err(e) => self.notify_user(e, true, cx),
            }
        } else {
            match crate::voice::Mic::start() {
                Ok(mic) => {
                    self.andrew_mic = Some(mic);
                    self.notify_user("Listening — press Stop when you have finished talking.", false, cx);
                }
                Err(e) => self.notify_user(e, true, cx),
            }
        }
        cx.notify();
    }

    /// One turn out of the composer: what was typed, what was said, or both.
    fn andrew_turn(&mut self, key: String, voice: Option<String>, cx: &mut Context<Root>) {
        let text = self
            .andrew_text
            .as_ref()
            .map(|i| i.read(cx).text().trim().to_string())
            .unwrap_or_default();
        if text.is_empty() && voice.is_none() {
            self.notify_user("Write the message first.", true, cx);
            return;
        }
        if let Some(input) = self.andrew_text.as_ref() {
            input.update(cx, |i, cx| i.set_text("", cx));
        }
        let mode = if self.andrew_chat_exec { "execute" } else { "plan" };
        self.andrew_flight = Some(key.clone());
        let valley = valley::Valley::from_parts(self.engine.settings().valley.clone());
        let valley_poll = valley::Valley::from_parts(self.engine.settings().valley.clone());
        let mode_owned = mode.to_string();
        let send_key = key.clone();
        let job = self.engine.runtime().spawn(async move {
            match voice {
                Some(wav) => valley.chat_voice(&send_key, &text, &mode_owned, &wav).await,
                None => valley.chat_mode(&send_key, &text, &mode_owned, false).await,
            }
        });

        // The live poller: rides beside the turn, re-reading the session
        // every 3 s and swapping the cached transcript for the fresh one
        // until the turn's own task clears the flight flag.
        let poll_key = key.clone();
        let poller = cx.spawn(async move |this, cx| loop {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let still = this.update(cx, |this, _cx| {
                this.andrew_flight.as_deref() == Some(poll_key.as_str())
            });
            match still {
                Ok(true) => {}
                _ => break,
            }
            if let Ok(read) = valley_poll.read_session(&poll_key).await {
                let _ = this.update(cx, |this, cx| {
                    this.andrew_talks.insert(poll_key.clone(), Load::Ready(read));
                    // Andrew's work streams in at the end: follow it down.
                    this.andrew_talk_scroll.scroll_to_bottom();
                    cx.notify();
                });
            }
        });
        self.track(poller);

        let done_key = key.clone();
        let task = cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |this, cx| {
                // The cached transcript predates the new turn: drop it so
                // the page reads the fresh one (andrew_send_open's way).
                this.andrew_talks.remove(&done_key);
                if this.andrew_flight.as_deref() == Some(done_key.as_str()) {
                    this.andrew_flight = None;
                }
                match result {
                    Ok(Ok(out)) => {
                        if !out.graph().is_empty() {
                            this.andrew_graph = Some((done_key.clone(), out.graph().to_vec()));
                        }
                        if let (Some(model), Some(ms)) = (out.model.as_ref(), out.duration_ms) {
                            if !model.is_empty() {
                                this.andrew_turn_facts.insert(
                                    done_key.clone(),
                                    (model.clone(), ms, out.reply.trim().to_string()),
                                );
                            }
                        }
                        this.notify_user(
                            if this.andrew_chat_exec { "Execute turn finished." } else { "Andrew answered." },
                            false,
                            cx,
                        );
                    }
                    Ok(Err(e)) => this.notify_user(e, true, cx),
                    Err(e) => this.notify_user(e.to_string(), true, cx),
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    /// Stops a turn in flight: interrupts Andrew mid-run (the Campfires
    /// instruct line's mechanism) and clears the flight flag — the poller
    /// unwinds on its next tick.
    fn andrew_chat_stop(&mut self, key: String, cx: &mut Context<Root>) {
        self.andrew_flight = None;
        let valley = valley::Valley::from_parts(self.engine.settings().valley.clone());
        let stop_key = key.clone();
        let job = self
            .engine
            .runtime()
            .spawn(async move { valley.chat_mode(&stop_key, "Stop there.", "plan", true).await });
        let task = cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |this, cx| {
                this.andrew_talks.remove(&key);
                match result {
                    Ok(Ok(_)) => this.notify_user("Interrupt sent — Andrew holds.", false, cx),
                    Ok(Err(e)) => this.notify_user(e, true, cx),
                    Err(e) => this.notify_user(e.to_string(), true, cx),
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    /// Opens Andrew's chat with text waiting in the composer - handed over
    /// from a rescue report's "Ask Andrew" action (Father 19 Nov 2026:
    /// "escalate_human clearly should allow the user to react to the
    /// needs of that"). No send until he presses Send.
    pub(super) fn ask_andrew(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Root>,
    ) {
        self.andrew_prefill = Some(text);
        self.andrew_read = Some("andrew".to_string());
        self.navigate(super::root::Route::AndrewChat("andrew".to_string()), window, cx);
    }

    /// Flips the composer's lane (plan = conversational, execute = the
    /// specialist team with a task graph). State only: the mode rides
    /// with the next send, never touching a turn in flight. (Father,
    /// 17 Nov 2026: "1st class control panel and chat agent".)
    fn andrew_toggle_lane(&mut self, exec: bool, cx: &mut Context<Root>) {
        self.andrew_chat_exec = exec;
        cx.notify();
    }

    /// Opens the thread with a message handed in (the New-session dialog's
    /// opening line): sends it and drops the cached transcript so the page
    /// reloads with the turn in it.
    pub(super) fn andrew_send_open(&mut self, key: &str, text: String, cx: &mut Context<Root>) {
        let valley = valley::Valley::from_parts(self.engine.settings().valley.clone());
        let key_for_job = key.to_string();
        let key = key.to_string();
        let job = self
            .engine
            .runtime()
            .spawn(async move { valley.chat(&key_for_job, &text, false).await });
        let task = cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(_)) => {
                        // The cached transcript predates the new turn: drop
                        // it so the page reads the fresh one.
                        this.andrew_talks.remove(&key);
                        this.notify_user("Sent - Andrew is thinking.", false, cx);
                    }
                    Ok(Err(e)) => this.notify_user(e, true, cx),
                    Err(e) => this.notify_user(e.to_string(), true, cx),
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    /// The page: Andrew's conversations, the one Dad is reading, and the
    /// composer.
    pub(super) fn render_andrew_chat(&mut self, key: &str, cx: &mut Context<Self>) -> AnyElement {
        self.maybe_load_andrew_sessions(cx);
        let theme = cx.theme();
        self.load_andrew_transcript(key, cx);

        // The composer is made before the page is laid out: rendering
        // borrows the page's state, and making it later would fight that
        // borrow (the campfires page hit this first).
        if self.andrew_text.is_none() {
            self.andrew_text = Some(cx.new(|cx| TextInput::new(cx, "Say something to Andrew…").mono()));
        }
        let input = self
            .andrew_text
            .as_ref()
            .map(|i| i.clone())
            .unwrap_or_else(|| cx.new(|cx| TextInput::new(cx, "Say something to Andrew.").mono()));
        // A text handed in from another page (ask_andrew) waits in the
        // composer; the user sends it himself.
        if let Some(text) = self.andrew_prefill.take() {
            input.update(cx, |i, cx| i.set_text(text, cx));
        }

        let header = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .mx(px(29.))
            .mt(px(9.))
            .mb(px(6.))
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .min_w(px(0.))
                    .flex_1()
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child("Andrew"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_family(mono_font())
                            .text_color(theme.text_placeholder)
                            .text_ellipsis()
                            .child(key.to_string()),
                    ),
            )
            .child(
                Button::icon_only("mc-refresh", "refresh-cw")
                    .tooltip("Ask the valley for his conversations again")
                    .on_click(cx.listener(|this, _ev: &ClickEvent, _win: &mut Window, cx: &mut Context<Root>| {
                        this.andrew_sessions = None;
                        this.load_andrew_sessions(cx);
                    })),
            );

        // The right column: his conversations.
        let list = self.render_andrew_session_list(&theme, key, cx);
        // The left column: the transcript, then the composer.
        let picked = self.andrew_read.clone().unwrap_or_else(|| key.to_string());
        let turn_fact = self.andrew_turn_facts.get(&picked).cloned();
        let transcript = match self.andrew_talks.get(&picked) {
            None | Some(Load::Loading) => card(&theme)
                .mx(px(4.))
                .p(px(12.))
                .gap(px(8.))
                .child(spinner(
                    (SharedString::from(format!("mc-spin-{picked}")), picked.len()),
                    14.,
                    theme.text_placeholder,
                ))
                .child("Reading the conversation…"),
            Some(Load::Failed(e)) if e == "not-configured" => card(&theme)
                .mx(px(4.))
                .p(px(12.))
                .child(self.not_configured_card("andrew-chat-settings-valley", &theme, cx)),
            Some(Load::Failed(e)) => {
                let key_for_retry = picked.clone();
                let error_text = e.clone();
                card(&theme)
                    .mx(px(4.))
                    .p(px(12.))
                    .gap(px(10.))
                    .text_size(px(13.))
                    .text_color(theme.text_muted)
                    .child(error_text)
                    .child(
                        Button::new(SharedString::from(format!("mc-retry-{key_for_retry}")), "Try again")
                            .on_click(cx.listener(move |this, _ev: &ClickEvent, _win: &mut Window, cx: &mut Context<Root>| {
                                this.andrew_talks.remove(&key_for_retry);
                                this.load_andrew_transcript(&key_for_retry, cx);
                            })),
                    )
            }
            Some(Load::Ready(read)) => {
                let mut rows: Vec<AnyElement> = Vec::new();
                // WHY (work_8442b857dd): the 3s live poller swaps fresh
                // SessionReads mid-turn, so running-turn activity re-arrives
                // on every tick; this set renders each entry once per pass
                // across both wire shapes (meta.activity / turn_activity).
                let mut seen_activity: std::collections::HashSet<String> =
                    std::collections::HashSet::new();
                let last_assistant =
                    read.messages.iter().rposition(|t| t.role == "assistant");
                for (idx, turn) in read.messages.iter().enumerate() {
                    let who: String = if turn.role == "assistant" {
                        "Andrew".to_string()
                    } else if turn.role == "user" {
                        "Me".to_string()
                    } else {
                        turn.role.clone()
                    };
                    let (color, body_color) = if turn.role == "user" {
                        (theme.text_muted, theme.text_muted)
                    } else if turn.role == "assistant" {
                        (theme.text, theme.text)
                    } else {
                        (theme.text_placeholder, theme.text)
                    };
                    // One-line footer under Andrew's newest turn with the
                    // model and seconds POST /chat just reported. WHY (F10,
                    // docs/ui-scan-20261212.md): per-turn facts were sent by
                    // the valley and never shown. Only the turn just sent
                    // carries them; older turns keep what the store kept.
                    let footer = if Some(idx) == last_assistant {
                        match &turn_fact {
                            Some((model, ms, reply)) if reply.as_str() == turn.content.trim() => {
                                Some(
                                    div()
                                        .text_size(px(11.))
                                        .font_family(mono_font())
                                        .text_color(theme.text_placeholder)
                                        .child(format!("{} · {:.1}s", model, *ms as f64 / 1000.0))
                                        .into_any_element(),
                                )
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    rows.push(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color)
                                    .child(who),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(body_color)
                                    .whitespace_normal()
                                    .child(
                                        super::valley_item::clipped(&turn.content, 2000)
                                            .to_string(),
                                    ),
                            )
                            .children(footer)
                            // WHY (work_8442b857dd): persisted AND live
                            // activity renders under every turn, not only
                            // the newest; entries dedupe across poller
                            // ticks and across wire shapes by stable key.
                            .children(
                                super::activity::turn_activity_entries(turn, &read)
                                    .into_iter()
                                    .filter(|e| seen_activity.insert(e.key.clone()))
                                    .map(|e| {
                                        div()
                                            .text_size(px(10.5))
                                            .font_family(mono_font())
                                            .text_color(if e.running {
                                                theme.accent
                                            } else {
                                                theme.text_placeholder
                                            })
                                            .child(if e.running {
                                                format!("{} · running", e.label)
                                            } else {
                                                e.label.clone()
                                            })
                                            .into_any_element()
                                    })
                                    .collect::<Vec<AnyElement>>(),
                            )
                            .into_any_element(),
                    );
                }
                if read.messages.is_empty() {
                    rows.push(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_placeholder)
                            .child("No words yet — say hello.")
                            .into_any_element(),
                    );
                }
                card(&theme)
                    .mx(px(4.))
                    .p(px(12.))
                    .gap(px(14.))
                    .children(rows)
            }
        };
        let transcript_key = picked.clone();

        // The task graph from this conversation's last execute turn (Father,
        // 17 Nov 2026: "1st class control panel and chat agent" — his
        // specialist-team work should be visible, not only its final words).
        let graph_card = match self.andrew_graph.clone() {
            Some((graph_key, nodes)) if graph_key == picked => {
                let mut node_rows: Vec<AnyElement> = Vec::new();
                for node in &nodes {
                    let title = super::valley_item::clipped(
                        &if node.title.is_empty() {
                            "task".to_string()
                        } else {
                            node.title.clone()
                        },
                        120,
                    )
                    .to_string();
                    let status = if node.status.is_empty() {
                        "pending".to_string()
                    } else {
                        node.status.clone()
                    };
                    node_rows.push(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_family(mono_font())
                                    .text_size(px(12.5))
                                    .text_color(theme.text)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .font_family(mono_font())
                                    .text_size(px(11.))
                                    .text_color(theme.text_placeholder)
                                    .child(status),
                            )
                            .into_any_element(),
                    );
                }
                Some(
                    card(&theme)
                        .mx(px(4.))
                        .p(px(12.))
                        .gap(px(6.))
                        .child(section_title(&theme, "Task graph", None))
                        .children(node_rows),
                )
            }
            _ => None,
        };

        // The lane picker: Plan talks with him, Execute puts his specialist
        // team on the task. While a turn runs, Stop interrupts it (the
        // Campfires instruct line's mechanism).
        let in_flight = self.andrew_flight.as_deref() == Some(picked.as_str());
        let lane = div()
            .flex()
            .flex_none()
            .gap(px(4.))
            .child(
                Button::new("mc-lane-plan", "Plan")
                    .style(if self.andrew_chat_exec {
                        ButtonStyle::Ghost
                    } else {
                        ButtonStyle::Primary
                    })
                    .on_click(cx.listener(|this, _ev: &ClickEvent, _win: &mut Window, cx: &mut Context<Root>| {
                        this.andrew_toggle_lane(false, cx);
                    })),
            )
            .child(
                Button::new("mc-lane-exec", "Execute")
                    .style(if self.andrew_chat_exec {
                        ButtonStyle::Primary
                    } else {
                        ButtonStyle::Ghost
                    })
                    .on_click(cx.listener(|this, _ev: &ClickEvent, _win: &mut Window, cx: &mut Context<Root>| {
                        this.andrew_toggle_lane(true, cx);
                    })),
            );
        let composer = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .mx(px(4.))
            .flex_none()
            .child(
                div()
                    .w(px(360.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .min_w(px(0.))
                    .child(input),
            )
            // The microphone (Father, 12 Dec 2026): pressing it records, and
            // pressing it again stops and sends the words as sound.
            .child({
                let mic_key = picked.clone();
                let recording = self.andrew_mic.as_ref().map(|m| m.seconds());
                let label = match recording {
                    Some(secs) => format!("Stop and send · {secs:.0}s"),
                    None => "Speak".to_string(),
                };
                Button::new("mc-mic", label)
                    .style(if recording.is_some() { ButtonStyle::Danger } else { ButtonStyle::Ghost })
                    .tooltip("Talk to Andrew — your voice goes to him as sound, and he writes it down")
                    .on_click(cx.listener(move |this, _ev: &ClickEvent, _win: &mut Window, cx: &mut Context<Root>| {
                        this.andrew_mic_toggle(mic_key.clone(), cx);
                    }))
            })
            .child(lane)
            .child(
                Button::new("mc-send", "Send")
                    .style(ButtonStyle::Primary)
                    .on_click(cx.listener(move |this, _ev: &ClickEvent, _win: &mut Window, cx: &mut Context<Root>| {
                        this.andrew_chat_send(transcript_key.clone(), cx);
                    })),
            )
            .when(in_flight, |d| {
                let flight_key = picked.clone();
                d.child(
                    Button::new("mc-chat-stop", "Stop")
                        .style(ButtonStyle::Danger)
                        .on_click(cx.listener(move |this, _ev: &ClickEvent, _win: &mut Window, cx: &mut Context<Root>| {
                            this.andrew_chat_stop(flight_key.clone(), cx);
                        })),
                )
            });

        // WHY the conversation has a box of its own (Father, 12 Dec 2026:
        // "it doesnt scroll the chat or the session list"): the page used to
        // be one whole-page scroll box with a flex_1 body, so the body was
        // given exactly the window's height. The conversation was taller than
        // its box, no overflow was reported, the page had nothing to scroll,
        // and the words ran past the window edge with the composer below it,
        // out of reach. Now the conversation scrolls inside its own box and
        // the composer stays put at the bottom, where you can reach it.
        // work_1fedc37a1c (Cause 1): .items_start() here made the cross size
        // (height) of the conversation column content-based instead of
        // stretching, so #mc-talk resolved height:100% against an indefinite
        // parent and max_offset was always 0 - the wheel clamped to [0,0] and
        // the thumb sat at the 24px fallback. Dropping it lets the column
        // stretch to body's definite height (body is flex_1 in the fixed page
        // column). The session card keeps its own items_start wrapper below,
        // which is what items_start was originally for.
        let body = div()
            .flex()
            .gap(px(12.))
            .px(px(6.))
            .flex_1()
            .min_h(px(0.))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    // WHY a painted scrollbar (work_1f22261edd, Father, 12
                    // Dec 2026 "it doesnt scroll the chat"): overflow_y_scroll
                    // clamps the transcript but draws no visible controls, so
                    // a long chat overflowed with no scroll affordance. gpui
                    // 0.2.2 ships no Scrollbar component over plain scroll
                    // divs, so the thumb is painted as an overlay beside the
                    // box, driven by the same andrew_talk_scroll handle the
                    // box tracks. Known limit: thumb geometry is sampled at
                    // render time, so it can lag a frame during fast scrolls.
                                        // WHY an interactive scrollbar (work_205f452fbe, Father,
                    // 25 Dec 2026: the thumbs are "display-only and do not
                    // reflect how much content is inside"). The painted thumb
                    // from work_1f22261edd had no input path (Lesson 23). It
                    // now has a REAL one, all through cx.listener closures:
                    //   - thumb-region .on_mouse_down -> Root::talk_drag =
                    //     (start_y, start_offset), talk_dragging = true;
                    //   - .on_mouse_move -> drag_offset(..) ->
                    //     ScrollHandle::set_offset (gpui-0.2.2 div.rs L3211):
                    //     the offset actually changes while dragging;
                    //   - .on_mouse_up -> ends the drag;
                    //   - .on_mouse_down outside the thumb -> page jump by one
                    //     viewport, clamped to max_offset.
                    // Geometry is proportional via scrollbar_geometry:
                    // thumb_h = viewport^2/content clamped to 24px, shrinking
                    // as content grows (600/2400 -> 120px; 600/5400 -> 66px).
                    .child({
                        let talk_scroll = self.andrew_talk_scroll.clone();
                        let viewport = talk_scroll.bounds().size.height;
                        let max = talk_scroll.max_offset().height;
                        let (thumb_top, thumb_h) =
                            scrollbar_geometry(viewport, max, talk_scroll.offset().y);
                        div()
                            .relative()
                            .flex_1()
                            .min_h(px(0.))
                            // Track: grab-or-page, one listener on the track.
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w: &mut Window, cx: &mut Context<Root>| {
                                let scroll = &this.andrew_talk_scroll;
                                let vp = scroll.bounds().size.height;
                                let max = scroll.max_offset().height;
                                if max <= px(0.) { return; }
                                let local_y = e.position.y - scroll.bounds().origin.y;
                                let (thumb_top, thumb_h) = scrollbar_geometry(vp, max, scroll.offset().y);
                                let on_thumb = local_y >= thumb_top && local_y <= thumb_top + thumb_h;
                                if on_thumb {
                                    this.talk_drag = Some((e.position.y, scroll.offset().y));
                                    this.talk_dragging = true;
                                } else {
                                    let down = local_y > thumb_top + thumb_h;
                                    let page = f32::from(vp);
                                    let new = px((f32::from(scroll.offset().y) + if down { -page } else { page }).clamp(-f32::from(max), 0.0));
                                    scroll.set_offset(point(px(0.), new));
                                    // work_1fedc37a1c (Cause 2): set_offset does
                                    // not repaint (gpui div.rs L3211) and gpui
                                    // only refreshes on cx.has_active_drag();
                                    // call notify so the page jump is drawn.
                                    cx.notify();
                                }
                            }))
                            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _w: &mut Window, cx: &mut Context<Root>| {
                                if !this.talk_dragging { return; }
                                let Some((start_y, start_offset)) = this.talk_drag else { return; };
                                let scroll = &this.andrew_talk_scroll;
                                let vp = scroll.bounds().size.height;
                                let max = scroll.max_offset().height;
                                let (_t, th) = scrollbar_geometry(vp, max, scroll.offset().y);
                                let new = drag_offset(start_y, start_offset, e.position.y, vp, max, th);
                                scroll.set_offset(point(px(0.), new));
                                // work_1fedc37a1c (Cause 2): notify after the
                                // drag write or the drag moves nothing on
                                // screen (same reason as the page jump).
                                cx.notify();
                            }))
                            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _e: &MouseUpEvent, _w: &mut Window, cx: &mut Context<Root>| {
                                this.talk_dragging = false;
                                this.talk_drag = None;
                                // work_1fedc37a1c (Cause 2): repaint on drag end
                                // so the last frame of the drag is drawn.
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .id("mc-talk")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&talk_scroll)
                                    .child(transcript),
                            )
                            // Thumb: the grabbable, proportional control.
                            .child(
                                div()
                                    .id("mc-talk-thumb")
                                    .absolute()
                                    .top(thumb_top)
                                    .right(px(3.))
                                    .w(px(6.))
                                    .h(thumb_h)
                                    .rounded(px(3.))
                                    .bg(theme.border), // work_1f22261edd landing fix: rgb() out of scope, thumb uses the file theme token (E0425)
                            )
                    })
                    // The task graph rides above the composer: it belongs
                    // to the turn that produced it (Father, 17 Nov 2026:
                    // "1st class control panel and chat agent").
                    .children(graph_card)
                    .child(div().flex().flex_col().gap(px(10.)).child(composer)),
            )
            .child(list);

        page_fixed("andrew-chat-page")
            .child(header)
            .child(body)
            .into_any_element()
    }

    /// His conversations: the session list, one row each, the one open
    /// highlighted.
    fn render_andrew_session_list(
        &self,
        theme: &Theme,
        key: &str,
        cx: &mut Context<Root>,
    ) -> AnyElement {
        let picked = self.andrew_read.clone().unwrap_or_else(|| key.to_string());
        let mut rows: Vec<AnyElement> = Vec::new();
        match &self.andrew_sessions {
            None | Some(Load::Loading) => rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.5))
                    .text_color(theme.text_muted)
                    .child(spinner(
                        (SharedString::from(format!("mc-load-{key}")), key.len()),
                        11.,
                        theme.text_placeholder,
                    ))
                    .child("Reading his conversations…")
                    .into_any_element(),
            ),
            Some(Load::Failed(e)) if e == "not-configured" => {
                rows.push(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.text_placeholder)
                        .child(crate::valley::NOT_CONFIGURED)
                        .into_any_element(),
                );
            }
            Some(Load::Failed(e)) => rows.push(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.text_placeholder)
                    .child(format!("His conversations: {e}"))
                    .into_any_element(),
            ),
            Some(Load::Ready(list)) => {
                for row in list {
                    let id = row.session_id.clone();
                    let id_for_click = id.clone();
                    let meta = format!(
                        "{} · {} · {}",
                        row.phase.clone().unwrap_or_else(|| "chat".into()),
                        match row.message_count {
                            Some(n) => format!("{n} messages"),
                            None => "messages —".to_string(),
                        },
                        row.last_active.clone().unwrap_or_default(),
                    );
                    rows.push(
                        div()
                            .id(SharedString::from(format!("mc-sess-{id}")))
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .px(px(8.))
                            .py(px(6.))
                            .rounded(kit::corner(7.))
                            .cursor_pointer()
                            .hover(|s| s.bg(theme.ghost_hover))
                            .when(picked == id, |d| d.bg(theme.element_selected))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .truncate()
                                    .child(
                                        row.preview
                                            .clone()
                                            .filter(|p| !p.trim().is_empty())
                                            .unwrap_or_else(|| row.session_id.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text_placeholder)
                                    .truncate()
                                    .child(meta),
                            )
                            .on_click(cx.listener(move |this, _e: &ClickEvent, _w: &mut Window, cx: &mut Context<Root>| {
                                this.andrew_select(id_for_click.clone(), cx);
                            }))
                            .into_any_element(),
                    );
                }
                if rows.is_empty() {
                    rows.push(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_placeholder)
                            .child("No conversations yet.")
                            .into_any_element(),
                    );
                }
            }
        }
        // WHY the scroll sits on the rows and not on the card (Father,
        // 12 Dec 2026: "it doesnt scroll ... the session list"): a card that
        // is itself the scroll box had no height to clamp against, so its
        // rows ran on past the card and nothing scrolled. The rows get their
        // own ceiling and scroll, as the agent list does, and the title stays
        // put.
        // work_1fedc37a1c (Cause 1 companion): body no longer carries
        // .items_start(), so without a wrapper this card would stretch to
        // body's full height. gpui 0.2.2 has no per-child align-self builder
        // (styled.rs), so the non-stretch alignment moves onto a wrapper
        // owned by the card itself.
        div()
            .flex()
            .items_start()
            .child(
                card(&theme)
            .id("mc-sess-list")
            .flex_none()
            .w(px(320.))
            .p(px(10.))
            .gap(px(6.))
            .child(section_title(theme, "His conversations", None))
            // WHY (work work_e3900ee645, 25 Dec 2026): gpui 0.2.2 ships no
            // scrollbar for div-based scroll boxes, so the indicator is a
            // thin overlay thumb drawn from the scroll handle's offset: it
            // reads offset.y against max_offset.y each frame, sizes the
            // thumb from the content/track ratio, and only shows itself
            // when the rows actually overflow the 480px panel ceiling.
            .child(
                div()
                            .relative()
                            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _w: &mut Window, cx: &mut Context<Root>| {
                                // Drag apply (work_205f452fbe): maps the cursor
                                // delta through drag_offset -> set_offset, so
                                // dragging the sess thumb actually scrolls.
                                if !this.sess_dragging { return; }
                                let Some((start_y, start_offset)) = this.sess_drag else { return; };
                                let scroll = &this.andrew_sess_scroll;
                                let vp = scroll.bounds().size.height;
                                let max = scroll.max_offset().height;
                                let (_t, th) = scrollbar_geometry(vp, max, scroll.offset().y);
                                let new = drag_offset(start_y, start_offset, e.position.y, vp, max, th);
                                scroll.set_offset(point(px(0.), new));
                                // work_1fedc37a1c (Cause 2): notify after the
                                // sess drag write - set_offset draws nothing.
                                cx.notify();
                            }))
                            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _e: &MouseUpEvent, _w: &mut Window, cx: &mut Context<Root>| {
                                this.sess_dragging = false;
                                this.sess_drag = None;
                            }))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w: &mut Window, cx: &mut Context<Root>| {
                                // Track page jump (work_205f452fbe): click outside
                                // the thumb pages by one viewport, clamped.
                                let scroll = &this.andrew_sess_scroll;
                                let vp = scroll.bounds().size.height;
                                let max = scroll.max_offset().height;
                                if max <= px(0.) { return; }
                                let local_y = e.position.y - scroll.bounds().origin.y;
                                let (thumb_top, thumb_h) = scrollbar_geometry(vp, max, scroll.offset().y);
                                let on_thumb = local_y >= thumb_top && local_y <= thumb_top + thumb_h;
                                if !on_thumb {
                                    let down = local_y > thumb_top + thumb_h;
                                    let page = f32::from(vp);
                                    let new = px((f32::from(scroll.offset().y) + if down { -page } else { page }).clamp(-f32::from(max), 0.0));
                                    scroll.set_offset(point(px(0.), new));
                                    // work_1fedc37a1c (Cause 2): notify after
                                    // the sess page jump so it repaints.
                                    cx.notify();
                                }
                            }))
                            .child(
                    div().id("mc-sess-rows-box").child(
                        {
                            let handle = &self.andrew_sess_scroll;
                            // (work_e3900ee645 verify fix): gpui::Size fields are
                            // width/height, not .y, and Pixels has no Mul<Pixels>,
                            // so the ratio math runs in f32 and converts back.
                            let offset = handle.offset().y;
                            let max_off = handle.max_offset().height;
                            let clamped_h = px(480.);
                            let track = clamped_h;
                            // work_205f452fbe: geometry now comes from the shared
                            // proportional scrollbar_geometry (viewport^2/content
                            // clamped to 24px), superseding the hand-rolled ratio
                            // so both panels measure the thumb the same way.
                            let (thumb_top, thumb_h_raw) = scrollbar_geometry(track, max_off, offset);
                            let overflow = max_off > px(0.);
                            let thumb_h = if overflow { thumb_h_raw } else { px(0.) };
                            // work_1fedc37a1c (Cause 3): the old frac =
                            // (offset / max_off).clamp(0., 1.) was wrong-signed
                            // (offset is <= 0 while max_off > 0), so it always
                            // clamped to 0 and the thumb sat pinned at the top;
                            // scrollbar_geometry's thumb_top is already
                            // sign-correct and was discarded. Use it directly.
                            div()
                                .absolute()
                                .right_0()
                                .top_0()
                                .bottom_0()
                                .w(px(6.))
                                .when(overflow, |bar| {
                                    bar.child(
                                        div()
                                            .absolute()
                                    .top(thumb_top)
                                            .h(thumb_h)
                                            .w(px(6.))
                                            .rounded(px(3.))
                                            .bg(theme.text_placeholder.opacity(0.55))
                                            // work_1fedc37a1c: a 6px thumb is a
                                            // needle to hit with the cursor; an
                                            // invisible wider child widens the
                                            // grab area without changing the look.
                                            // work_1fedc37a1c: a 6px thumb is a
                                            // needle to hit; the 14px invisible
                                            // child widens the grab area. Thumb
                                            // grab handler (work_205f452fbe) moves
                                            // onto the thumb element itself.
                                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w: &mut Window, _cx: &mut Context<Root>| {
                                                // Thumb grab (work_205f452fbe): capture drag
                                                // start; the wrapper's on_mouse_move applies it.
                                                this.sess_drag = Some((e.position.y, this.andrew_sess_scroll.offset().y));
                                                this.sess_dragging = true;
                                            }))
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left(px(-4.))
                                                    .top(px(0.))
                                                    .w(px(14.))
                                                    .h_full()
                                                    .bg(theme.text_placeholder.opacity(0.))
                                            ),
                                    )
                                })
                        },
                    ).child(
                        // WHY the rows box keeps its own scroll container, unchanged
                        // from the 12 Dec fix (Father: "it doesnt scroll ... the
                        // session list"): the card must not become the scroll box.
                        div()
                            .id("mc-sess-rows")
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .max_h(px(480.))
                            .overflow_y_scroll()
                            // WHY (work work_e3900ee645, 25 Dec 2026): track the
                            // handle so the scrollbar overlay can read its offset
                            // and show that the panel overflows.
                            .track_scroll(&self.andrew_sess_scroll)
                            .children(rows),
                    ),
                ),
            ),
                ),
            )
            .into_any_element()
    }
}
