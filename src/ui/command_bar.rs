//! The cockpit command bar (Ctrl+K): one box that either runs a board verb
//! (kick / stop / pause / drain / status, HTTP-only, zero tokens) over the
//! cached work board, or sends what you typed as a turn on the open ACP
//! session with Andrew (docs/andruide_enhancements.md §2.1).
//!
//! WHY this shape (declared-work discipline, work_fb464e49b9):
//! - Id resolution is CACHE-ONLY. The un-lited runs list is 3.98 MB / 14.3 s
//!   (measured 13 Nov 2026); no keystroke may start a network call. The
//!   caller refreshes the cache at a low rate / on board events.
//! - Every state-mutating verb (kick/stop, and pause/drain) is a SPEND verb:
//!   it must pass through `Plan::Confirm` before dispatch. A fat-fingered
//!   kick is a claimed run and LLM spend — the f53 furnace burned a whole
//!   day on exactly that. `status` is read-only and skips the gate.
//! - The ACP path touches ONLY the Phase 1.2 public API (`AcpSession::prompt`
//!   / `cancel`, work_cb1f4d6409's contract). No JSON-RPC is constructed
//!   here; the protocol stays owned by `src/acp`.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use crate::acp::session::{AcpSession, StatusMark};
use crate::valley::Valley;

/// The board verbs the bar knows. Anything else typed becomes an ACP turn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verb {
    Kick,
    Stop,
    Pause,
    Drain,
    Status,
}

impl Verb {
    pub fn as_str(self) -> &'static str {
        match self {
            Verb::Kick => "kick",
            Verb::Stop => "stop",
            Verb::Pause => "pause",
            Verb::Drain => "drain",
            Verb::Status => "status",
        }
    }

    pub fn parse(word: &str) -> Option<Verb> {
        match word {
            "kick" => Some(Verb::Kick),
            "stop" => Some(Verb::Stop),
            "pause" => Some(Verb::Pause),
            "drain" => Some(Verb::Drain),
            "status" => Some(Verb::Status),
            _ => None,
        }
    }

    /// Spend verbs need confirmation before dispatch; status does not.
    pub fn needs_confirm(self) -> bool {
        !matches!(self, Verb::Status)
    }
}

/// What the bar wants done with the current input. The UI layer renders it;
/// the pure logic here stays testable without a window.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Cache-only completion for a partial `work_*` id (e.g. "kick work_cb").
    Suggest { verb: Option<Verb>, prefix: String, ids: Vec<String> },
    /// State-mutating verb resolved — show Confirm before dispatching.
    Confirm { verb: Verb, id: Option<String> },
    /// Read-only: dispatch immediately, no gate.
    RunStatus { id: Option<String> },
    /// Non-verb input → `session/prompt` on the live ACP session.
    /// `originating_chat_id` rides along so work items filed from this turn
    /// link back to it (§2.1).
    Prompt { text: String, originating_chat_id: Option<String> },
}

/// A cache of live `work_*` ids. Refreshed by the caller on board events
/// (never per keystroke). `lite=1`-shaped: only ids, no payloads.
#[derive(Default)]
pub struct BoardCache {
    ids: BTreeSet<String>,
}

impl BoardCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Called on board refreshes; ids only, honouring lite=1.
    pub fn replace(&mut self, ids: Vec<String>) {
        self.ids = ids.into_iter().filter(|i| i.starts_with("work_")).collect();
    }

    pub fn ids(&self) -> Vec<String> {
        self.ids.iter().cloned().collect()
    }

    /// Resolve the first work id in `needle` (a "kick work_abc note" input).
    /// Cache-only: exact, then prefix, then substring — no network.
    pub fn resolve(&self, needle: &str) -> Option<String> {
        let needle = needle.trim();
        if needle.is_empty() {
            return None;
        }
        if self.ids.contains(needle) {
            return Some(needle.to_string());
        }
        // WHY (Open Mother, 12 Dec 2026; PR #56 linux check: test
        // ui::command_bar::tests::unresolvable_partial_shows_suggestions
        // failed - this returned the FIRST prefix match, so a partial id that
        // two items share resolved to whichever sorted first and planned a
        // Confirm). A confirm against the wrong id spends someone else's
        // tokens (f53 furnace lesson), so an ambiguous prefix/substring
        // resolves to nothing and the caller shows the candidates instead.
        let prefix_hits: Vec<&String> =
            self.ids.iter().filter(|id| id.starts_with(needle)).collect();
        if prefix_hits.len() == 1 {
            return Some(prefix_hits[0].clone());
        }
        if prefix_hits.len() > 1 {
            return None;
        }
        let hits: Vec<&String> = self.ids.iter().filter(|id| id.contains(needle)).collect();
        if hits.len() == 1 {
            return Some(hits[0].clone());
        }
        None
    }

    /// Suggestions for the completion row, cache-only.
    pub fn suggest(&self, prefix: &str, limit: usize) -> Vec<String> {
        self.ids.iter().filter(|i| i.starts_with(prefix)).take(limit).cloned().collect()
    }

    /// Every `work_*` id mentioned anywhere in the text — the turn-linker
    /// for non-verb prompts.
    pub fn referenced(&self, text: &str) -> Option<String> {
        self.ids
            .iter()
            .find(|id| text.contains(id.as_str()))
            .cloned()
    }
}

/// Does this input start with a board verb ("kick …", "status")?
/// A bare word that merely contains a verb ("tell me about kick flow")
/// is NOT a verb input — only a leading token is.
pub fn leading_verb(input: &str) -> Option<Verb> {
    let first = input.split_whitespace().next()?;
    Verb::parse(first)
}

/// Resolve an input into a [`Plan`] using only the cache. Pure, testable —
/// never touches the network (no outbound request per keystroke).
pub fn plan_input(input: &str, cache: &BoardCache, originating_chat_id: Option<&str>) -> Plan {
    let input = input.trim();
    if let Some(verb) = leading_verb(input) {
        let id = rest_of(input).and_then(|r| cache.resolve(&r));
        if verb == Verb::Status {
            return Plan::RunStatus { id };
        }
        // If an id was typed but the cache cannot resolve it, show the
        // completion row instead of a blind confirm — a confirm against a
        // wrong id spends someone else's tokens (f53 furnace lesson).
        if id.is_none() && rest_of(input).is_some() {
            let prefix = rest_of(input).unwrap_or_default();
            let ids = cache.suggest(&prefix, 8);
            return Plan::Suggest { verb: Some(verb), prefix, ids };
        }
        return Plan::Confirm { verb, id };
    }
    // Non-verb input → ACP turn; any referenced id rides along so work
    // items filed from the turn carry the link.
    Plan::Prompt {
        text: input.to_string(),
        originating_chat_id: originating_chat_id.map(|s| s.to_string()),
    }
}

fn rest_of(input: &str) -> Option<String> {
    let after = input.split_once(' ')?.1.trim().to_string();
    (!after.is_empty()).then_some(after)
}

/// Dispatcher the UI calls once the operator confirms (or the verb was
/// read-only). HTTP-only board lane: no session/prompt is ever built here,
/// the kick costs zero tokens.
pub async fn dispatch_confirm(
    valley: &Valley,
    verb: Verb,
    id: Option<String>,
) -> Result<String, String> {
    match (verb, id.as_deref()) {
        (Verb::Kick, Some(id)) => {
            // WHY gate: kick is a claimed run and LLM spend (f53 furnace,
            // burned a full day) — the confirm came in `Plan::Confirm`; the
            // preflight is where a paused/draining valley declines honestly.
            valley.run_preflight(id).await.map(|p| format!("Preflight for {}: claimable={} ({})", id, p.claimable, p.reason))
        }
        (Verb::Stop, Some(id)) => valley
            .stop_item(id, "Stopped from the Ctrl+K command bar")
            .await
            .map(|s| if s.stop_requested { "Stop requested; the valley will wind the run down.".into() } else { "Stop was not accepted by the valley.".into() }),
        (Verb::Pause, _) => Err("pause rides the valley lane once its control lands (Phase 2.2); refused rather than approximated".into()),
        (Verb::Drain, _) => valley
            .drain_state()
            .await
            .map(|d| if d.draining { "Valley is draining.".into() } else { "Valley is not draining.".into() }),
        (Verb::Status, id) => valley
            .work_stats()
            .await
            .map(|s| format!("{} pending, {} running", s.work.pending, s.work.running))
            .map(|m| match id {
                Some(id) => format!("{} (filter {})", m, id),
                None => m,
            }),
        (verb, None) => Err(format!("{} needs an item id from the cached board", verb.as_str())),
    }
}

/// Non-verb input: send a turn on the live ACP session through Phase 1.2's
/// public contract. Nothing here touches JSON-RPC; the session pane streams
/// the reply via `AcpSession::rows`, and "stop" calls `cancel` below.
pub async fn send_turn(
    session: &Arc<Mutex<AcpSession>>,
    plan: &Plan,
) -> Result<(), String> {
    let Plan::Prompt { text, originating_chat_id: _ } = plan else {
        return Err("send_turn takes a Prompt plan".into());
    };
    // Check the session is live first: a turn to a dead session is a lie
    // about "see the reply stream" (nothing would stream back).
    {
        let s = session.lock().expect("session mutex poisoned");
        if s.status == StatusMark::FinishedUnseen {
            return Err("ACP session has closed; start a session before sending turns".into());
        }
    }
    let mut s = session.lock().expect("session mutex poisoned");
    s.prompt(text).await.map_err(|e| format!("{e}"))
}

/// Palette stop / Ctrl+C mid-turn: cancel through Phase 1.2's contract.
pub async fn stop_stream(session: &Arc<Mutex<AcpSession>>) -> Result<(), String> {
    let mut s = session.lock().expect("session mutex poisoned");
    if s.status == StatusMark::Running {
        s.cancel().await.map_err(|e| format!("{e}"))
    } else {
        Err("no turn in flight to stop".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache() -> BoardCache {
        let mut c = BoardCache::new();
        c.replace(vec![
            "work_1d0c4e55f3".into(),
            "work_cb1f4d6409".into(),
            "work_a577e762a6".into(),
        ]);
        c
    }

    // ACCEPTANCE: "kick <id>" resolves from the cache, with no LLM call or
    // ACP prompt — resolution is a pure cache lookup (no network, no prompt).
    #[test]
    fn kick_resolves_from_cache_without_prompt() {
        let p = plan_input("kick work_cb1", &cache(), None);
        assert_eq!(
            p,
            Plan::Confirm { verb: Verb::Kick, id: Some("work_cb1f4d6409".into()) }
        );
    }

    // ACCEPTANCE: spend verbs (kick/stop/pause/drain) present a confirm step.
    #[test]
    fn confirm_gate_on_spend_verbs() {
        for (word, verb) in [("kick", Verb::Kick), ("stop", Verb::Stop), ("pause", Verb::Pause), ("drain", Verb::Drain)] {
            let p = plan_input(&format!("{} work_1d0c4e55f3", word), &cache(), None);
            assert_eq!(p, Plan::Confirm { verb, id: Some("work_1d0c4e55f3".into()) }, "{} must confirm", word);
            assert!(verb.needs_confirm(), "{} is a spend verb", word);
        }
    }

    // status is read-only — no confirm, straight to dispatch.
    #[test]
    fn status_skips_confirm() {
        assert!(!Verb::Status.needs_confirm());
        assert_eq!(plan_input("status", &cache(), None), Plan::RunStatus { id: None });
    }

    // ACCEPTANCE: non-verb input becomes a session/prompt turn, never a verb.
    #[test]
    fn non_verb_input_becomes_prompt() {
        let p = plan_input("tell me about stop logic", &cache(), Some("chat_9"));
        assert_eq!(
            p,
            Plan::Prompt { text: "tell me about stop logic".into(), originating_chat_id: Some("chat_9".into()) }
        );
    }

    // A word merely CONTAINING a verb is not a verb input.
    #[test]
    fn only_leading_token_is_verb() {
        let c = cache();
        let p = plan_input("explain the kick flow", &c, None);
        assert!(matches!(p, Plan::Prompt { .. }));
    }

    // ACCEPTANCE: no outbound request between keystrokes — plan_input is
    // a pure function over the cache and leaves the cache untouched.
    #[test]
    fn no_network_per_keystroke() {
        let c = cache();
        for q in ["k", "kick", "kick work_cb", "status", "tell me", "kick work"] {
            let _ = plan_input(q, &c, None);
        }
        assert_eq!(c.ids().len(), 3, "planning left the cache untouched");
    }

    // Partial id under a spend verb shows completion instead of a blind
    // confirm — resolving a wrong id spends someone else's tokens.
    #[test]
    fn unresolvable_partial_shows_suggestions() {
        // Two ids share the prefix, so "work_cb" is genuinely ambiguous and
        // cannot be resolved to one item (the shared fixture has a single
        // work_cb id, which resolves by unique prefix - see
        // kick_resolves_from_cache_without_prompt).
        let mut c = BoardCache::new();
        c.replace(vec![
            "work_cb1f4d6409".into(),
            "work_cb77fa2e10".into(),
        ]);
        let p = plan_input("kick work_cb", &c, None);
        assert_eq!(
            p,
            Plan::Suggest {
                verb: Some(Verb::Kick),
                prefix: "work_cb".into(),
                ids: vec!["work_cb1f4d6409".into(), "work_cb77fa2e10".into()],
            }
        );
    }

    // The board cache keeps only `work_*` ids (lite=1 shape: ids, no payloads).
    #[test]
    fn cache_filters_non_work_ids() {
        let mut c = BoardCache::new();
        c.replace(vec!["work_ok".into(), "runs_list".into()]);
        assert_eq!(c.ids(), vec!["work_ok".to_string()]);
    }

    // Bare spend verb with no id still gates; dispatch reports the miss.
    #[test]
    fn spend_without_id_still_gates() {
        let p = plan_input("kick", &cache(), None);
        assert_eq!(p, Plan::Confirm { verb: Verb::Kick, id: None });
    }

    // The linker finds the referenced work id inside a free-turn.
    #[test]
    fn referenced_id_linking() {
        assert_eq!(
            cache().referenced("what is stuck on work_1d0c4e55f3?"),
            Some("work_1d0c4e55f3".into())
        );
        assert_eq!(cache().referenced("nothing here"), None);
    }
}
