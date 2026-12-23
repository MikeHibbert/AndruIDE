//! The valley: Andrew's work board, read live over his REST API.
//!
//! Andrew (the orchestrator behind Campfire Valley) publishes his board on a
//! Basic-auth'd HTTP API. This module is the client for it — the Valley page
//! in the UI fronts the board reads the way the Usage page fronts
//! fleet::usage, and the "Review with Andrew" conversations ride `chat()`.
//!
//! Configuration: `[settings.valley]` in config.toml (Settings › Valley)
//! first, then the environment, so no valley credentials are ever baked
//! into this public repo:
//! - config: `base_url` / `user` / `password`
//! - env:    `ANDRUIDE_VALLEY_URL` (base of Andrew's UI proxy, default
//!           `http://localhost:8001`), `ANDRUIDE_VALLEY_USER` (Basic-auth
//!           user — unset means "not configured"), `ANDRUIDE_VALLEY_PASSWORD`

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One wording for every "valley is not configured" state. WHY (F12,
/// docs/ui-scan-20261212.md): the app had three different wordings across
/// pages and toasts; the helper card and toasts all read this constant.
pub const NOT_CONFIGURED: &str = "The valley isn't configured in this app yet.";

/// One item on Andrew's work board, as `GET /work` reports it.
#[derive(Debug, Clone, Deserialize)]
pub struct WorkItem {
    pub id: String,
    pub title: String,
    pub status: String,
    #[serde(default)]
    pub priority: i64,
    #[serde(default)]
    pub project: String,
    // Kept for the planned "running since" column on the running cards (v2);
    // reading them before then trips dead-code, hence the allow.
    #[allow(dead_code)]
    #[serde(default)]
    pub created_at: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub started_at: Option<String>,
    /// The kumbaya run working this item when it's claimed — the drill
    /// down to the job's conversation (Father, 12 Nov 2026: three levels,
    /// listing detail conversation).
    #[serde(default)]
    pub claim_run_id: Option<String>,
}

impl WorkItem {
    /// The claim run when the item carries a real one (an empty string
    /// reads as none). Kept for the v2 running-since/claim views.
    #[allow(dead_code)]
    pub fn claim_run(&self) -> Option<&str> {
        self.claim_run_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
}

/// One work item in full, as `GET /work/{id}` reports it — what the item
/// page shows. Andrew's answer carries far more fields; serde keeps only
/// what the page reads.
#[derive(Debug, Clone, Deserialize)]
pub struct ItemDetail {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub priority: i64,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub claim_run_id: Option<String>,
    /// Why a claim failed, when it did. The server sends `""` for some
    /// items and `null` for others (the null form broke the item page,
    /// Father 12 Nov 2026); both read as none.
    #[serde(default)]
    pub error: Option<String>,
    /// The item's log as it was worked, oldest entries first.
    #[serde(default)]
    pub progress_log: Vec<String>,
}

impl ItemDetail {
    /// The claim run when the item carries a real one.
    pub fn claim_run(&self) -> Option<&str> {
        self.claim_run_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// The failure text, when a real one is present. Null and `""` both read
    /// as none (the server sends null form in detail bodies, Father 12 Nov
    /// 2026).
    pub fn failed_text(&self) -> Option<&str> {
        self.error.as_deref().filter(|e| !e.trim().is_empty())
    }

    /// The log's newest entries, last first, capped for the page.
    pub fn recent_log(&self, n: usize) -> Vec<&str> {
        self.progress_log
            .iter()
            .rev()
            .take(n)
            .map(String::as_str)
            .collect()
    }
}

/// The answer to a run-now kick (`POST /work/{id}/run`): the valley reports
/// an honest state rather than a blanket success (work_6eaa46ff19 - drain
/// mode and a paused project both decline). Father, 20 Nov 2026: "on the
/// Item work_* page there no way to kick a job now, can you build that now".
#[derive(Debug, Clone, Default, Deserialize)]
pub struct KickOutcome {
    #[serde(default)]
    pub kicked: bool,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub reason: String,
}

impl KickOutcome {
    /// The line the item page shows: the valley's own words when it
    /// declined, a plain sentence on the two successes.
    pub fn message(&self) -> String {
        let reason = self.reason.trim();
        match self.state.as_str() {
            "kicked" => "Kicked - a worker picked this up now.".into(),
            "queued" => {
                if reason.is_empty() {
                    "Queued - a worker is already active; it will pick this up next round.".into()
                } else {
                    format!("Queued - {reason}")
                }
            }
            _ => {
                if reason.is_empty() {
                    format!("The kick was declined ({}).", self.state)
                } else {
                    format!("The kick was declined: {reason}")
                }
            }
        }
    }
}

/// The answer to the item stop control (`POST /work/{id}/stop`): the board
/// flags the item and the engine halts it at the next verse boundary. A stop
/// is terminal, not a requeue (judge_stop lesson, work_669f9b244b).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StopOut {
    #[serde(default)]
    pub stop_requested: bool,
}

/// The valley's drain state (`GET /admin/drain`): draining means the queue
/// takes no new claims while in-flight work finishes. Read here so Triage can
/// say why a kick would be declined before the operator presses it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct DrainState {
    #[serde(default)]
    pub draining: bool,
    #[serde(default)]
    pub active_runs: i64,
    #[serde(default)]
    pub running_items: i64,
    #[serde(default)]
    pub since: Option<String>,
}

/// One investigation report (`POST /work/{id}/investigate`): the judge's
/// verdict on whether the item is healthy work, stalled, or dead, with the
/// reasons it gave. The report is persisted on the valley; `report_file`
/// names it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Investigation {
    #[serde(default)]
    pub item_id: String,
    #[serde(default)]
    pub investigated_at: String,
    #[serde(default)]
    pub elapsed_hours: f64,
    #[serde(default)]
    pub verdict: InvestigationVerdict,
    #[serde(default)]
    pub report_file: String,
}

/// The judge's one-line verdict inside an investigation report.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct InvestigationVerdict {
    /// `healthy` | `stalled` | `dead` (empty when the judge could not parse).
    #[serde(default)]
    pub choice: String,
    #[serde(default)]
    pub reasons: Vec<String>,
    #[serde(default)]
    pub parsed: bool,
}

/// Andrew's `/ready` payload — service health at a glance.
#[derive(Debug, Clone, Deserialize)]
pub struct ReadyOut {
    #[serde(default)]
    pub service: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub draining: bool,
    /// The contract capabilities this valley advertises (contract v1:
    /// bare valleys say ["agent"], Andrew's tier adds the work board).
    /// A valley without the work tier gets the graceful "campers take
    /// work by handoff" card instead of an error (Father, 12 Nov 2026,
    /// on Valley A: "it doesn't have an API work endpoint... it's just
    /// a campfire valley").
    #[serde(default)]
    pub capabilities: Vec<String>,
}

impl ReadyOut {
    /// Does this valley run the work board (the /work surface)?
    pub fn has_work_tier(&self) -> bool {
        // Andrew's tier keeps serving the board regardless of how the
        // capability marker evolves, so an EMPTY list reads as Andrew
        // (backwards-compatible with builds that never sent the field).
        self.capabilities.is_empty()
            || self
                .capabilities
                .iter()
                .any(|c| c == "planner" || c == "work")
    }
}

/// One read of the valley: the whole board plus the service pill.
#[derive(Debug, Clone)]
pub struct ValleyStatus {
    pub items: Vec<WorkItem>,
    pub ready: Option<ReadyOut>,
}

/// Per-status item counts across the board.
pub fn counts(items: &[WorkItem]) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for item in items {
        *out.entry(item.status.clone()).or_default() += 1;
    }
    out
}

/// The board lanes in the order the page shows them; any other status is
/// appended after these.
pub const LANES: [&str; 6] = [
    "running",
    "blocked",
    "pending",
    "completed",
    "stopped",
    "failed",
];

/// A valley invite, decoded from a paste or a QR (first run, Father 12 Nov
/// 2026): `andruide://join?base=…&user=…&password=…`, percent-encoded. A bare
/// http(s) URL joins with no credentials — the valley decides if it wants any.
#[derive(Debug, PartialEq)]
pub struct JoinParts {
    pub base: String,
    pub user: String,
    pub password: String,
}

/// Percent-decodes a query value. `+` stays `+` deliberately: invites carry
/// passwords, and only the generator's `%2B` form may produce one.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parses a pasted Valley invite; None says the text isn't one.
pub fn parse_join(input: &str) -> Option<JoinParts> {
    let s = input.trim();
    if s.starts_with("http://") || s.starts_with("https://") {
        // A plain base URL: a valley that needs no credentials.
        return Some(JoinParts {
            base: s.trim_end_matches('/').to_string(),
            user: String::new(),
            password: String::new(),
        });
    }
    let query = s.strip_prefix("andruide://join?")?;
    let mut base = None;
    let mut user = String::new();
    let mut password = String::new();
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=')?;
        match key.to_ascii_lowercase().as_str() {
            "base" => base = Some(percent_decode(value).trim_end_matches('/').to_string()),
            "user" => user = percent_decode(value),
            "password" | "pass" => password = percent_decode(value),
            // Unknown fields are ignored — the contract's tolerance rule.
            _ => {}
        }
    }
    let base = base?;
    if base.is_empty() {
        return None;
    }
    Some(JoinParts {
        base,
        user,
        password,
    })
}

/// Read-only client for Andrew's valley API.
pub struct Valley {
    http: reqwest::Client,
    base: String,
    user: Option<String>,
    password: Option<String>,
    // Learned on the first read that comes back as the valley's HTML front
    // door: nginx-fronted valleys keep the API under /api, so a bare base
    // (a hand-typed Settings entry or a bare-URL join, Father's 13 Nov
    // 2026 screenshots) self-heals by retrying under /api. OnceLock keeps
    // the client Send+Sync while the prefix sticks for its lifetime.
    prefix: std::sync::OnceLock<String>,
}

impl Valley {
    /// Builds a client: config.toml's [settings.valley] first, then the
    /// ANDRUIDE_VALLEY_* environment variables, then the defaults. An auth
    /// field unset means the page shows its "not configured" card instead
    /// of fetching.
    pub fn from_parts(cfg: crate::config::ValleySettings) -> Self {
        let pick = |cfg_v: &str, env_k: &str| {
            let c = cfg_v.trim();
            if !c.is_empty() {
                Some(c.to_string())
            } else {
                std::env::var(env_k).ok().filter(|v| !v.trim().is_empty())
            }
        };
        let base = pick(&cfg.base_url, "ANDRUIDE_VALLEY_URL")
            .unwrap_or_else(|| "http://localhost:8001".into());
        let user = pick(&cfg.user, "ANDRUIDE_VALLEY_USER");
        let password = pick(&cfg.password, "ANDRUIDE_VALLEY_PASSWORD");
        // Gzip on: the valley's heavy reads arrive MB-sized and the wire time is
        // most of the perceived slowness; the gzip transfer cuts them to a
        // fraction (Father's 13 Nov reports: slow reads + decode errors).
        // Timeout 120s: reads can legitimately take tens of seconds while campers
        // run; beyond that the read is a hang and should surface as an error the
        // page can retry, not block a render forever.
        let http = reqwest::Client::builder()
            .gzip(true)
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            base,
            user,
            password,
            prefix: std::sync::OnceLock::new(),
        }
    }

    /// Whether credentials are configured; the page fetches only when true.
    pub fn configured(&self) -> bool {
        self.user.is_some() && self.password.is_some()
    }

    /// The URL for one API path under the current base and learned prefix.
    fn url_for(&self, path: &str) -> String {
        let prefix = self.prefix.get().map(String::as_str).unwrap_or("");
        format!("{}{}{}", self.base.trim_end_matches('/'), prefix, path)
    }

    /// Learning is available until the prefix is set — and never on a base
    /// that already carries the /api tail (learning there would double it).
    fn can_learn(&self) -> bool {
        self.prefix.get().is_none()
            && !self
                .base
                .trim_end_matches('/')
                .to_ascii_lowercase()
                .ends_with("/api")
    }

    /// The valley's nginx answers unknown bare-host paths with the HTML
    /// front door (verified live 13 Nov 2026: GET /kumbayas/runs on
    /// localhost:8001 → 200 text/html). HTML says we hit the door, not the
    /// API. (Father: "still not working" on item detail + campfires.)
    fn looks_like_html(resp: &reqwest::Response) -> bool {
        resp.headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.trim().to_ascii_lowercase().starts_with("text/html"))
            .unwrap_or(false)
    }

    fn auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let (Some(user), Some(password)) = (&self.user, &self.password) {
            req.basic_auth(user, Some(password))
        } else {
            req
        }
    }

    /// One GET against the valley, with Basic auth when configured.
    async fn get(&self, path: &str) -> Result<reqwest::Response, String> {
        let url = self.url_for(path);
        let mut resp = self
            .auth(self.http.get(&url))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            let url = self.url_for(path);
            resp = self
                .auth(self.http.get(&url))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map_err(|e| format!("The valley answered {e}"))
    }

    /// Reads the whole board and the service pill in one go.
    pub async fn status(&self) -> Result<ValleyStatus, String> {
        let resp = self
            .get("/work")
            .await
            .map_err(|e| format!("The board: {e}"))?;
        // The 200 body is a bare JSON list of items.
        let items: Vec<WorkItem> = resp
            .json()
            .await
            .map_err(|e| format!("The board isn't the shape we expect: {e}"))?;
        // The pill is best-effort: a service hiccup only hides it, the board still shows.
        let ready: Option<ReadyOut> = match self.get("/ready").await {
            Ok(r) => r.json::<ReadyOut>().await.ok(),
            Err(_) => None,
        };
        Ok(ValleyStatus { items, ready })
    }

    /// One conversational turn with Andrew: POST /chat with
    /// `{session_id, message, mode, interrupt}`. With `interrupt` set
    /// (AndruIDE's Campfires instruct line) Andrew stops a running turn to
    /// listen — feedback or training mid-run, at Father's direction.
    /// On an nginx-backed valley the base ends in `/api`, so this reaches
    /// his core's chat route either way.
    pub async fn chat(
        &self,
        session_id: &str,
        message: &str,
        interrupt: bool,
    ) -> Result<String, String> {
        // Plan mode, the conversational lane every older caller rides.
        // Execute mode (chat_mode) is the Father's 17 Nov 2026 ask: "1st
        // class control panel and chat agent" — the composer can dispatch
        // the specialist team and show the task graph.
        self.chat_mode(session_id, message, "plan", interrupt)
            .await
            .map(|out| out.reply_text())
    }

    /// A chat turn with an explicit mode (`plan` = conversational, or
    /// `execute` = the specialist team graph). Returns the full ChatOut so
    /// execute turns can surface Andrew's state_graph — the task nodes he
    /// is working through. WHY: Father, 17 Nov 2026, "make it a 1st class
    /// control panel and chat agent for us to interact with and create."
    pub async fn chat_mode(
        &self,
        session_id: &str,
        message: &str,
        mode: &str,
        interrupt: bool,
    ) -> Result<ChatOut, String> {
        self.post_chat(ChatIn {
            session_id: session_id.to_string(),
            message: message.to_string(),
            mode: mode.to_string(),
            interrupt,
            wav_b64: String::new(),
        })
        .await
    }

    /// A spoken turn: the same /chat, carrying the recording instead of typed
    /// words. WHY (Father, 12 Dec 2026: "we're going to need to do some stt
    /// conversion" — his desktop STT app cannot paste into the window):
    /// Andrew transcribes `wav_b64` himself, so the words never travel through
    /// this computer's clipboard.
    pub async fn chat_voice(
        &self,
        session_id: &str,
        message: &str,
        mode: &str,
        wav_b64: &str,
    ) -> Result<ChatOut, String> {
        self.post_chat(ChatIn {
            session_id: session_id.to_string(),
            message: message.to_string(),
            mode: mode.to_string(),
            interrupt: false,
            wav_b64: wav_b64.to_string(),
        })
        .await
    }

    /// One chat turn on the wire, whichever lane built it.
    async fn post_chat(&self, body: ChatIn) -> Result<ChatOut, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let request = body;
        let mut url = self.url_for("/chat");
        let mut resp = self
            .auth(self.http.post(&url).json(&request))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach Andrew at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for("/chat");
            resp = self
                .auth(self.http.post(&url).json(&request))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach Andrew at {url}: {e}"))?;
        }
        let out: ChatOut = resp
            .error_for_status()
            .map_err(|e| format!("The valley answered {e}"))?
            .json()
            .await
            .map_err(|e| format!("Andrew's reply isn't the shape we expect: {e}"))?;
        Ok(out)
    }

    /// The valley's runs live: every kumbaya run (worker kicks, schedules,
    /// chats) with its verses — what the campfire is doing right now.
    pub async fn runs(&self) -> Result<Vec<RunSummary>, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        // lite=1 asks the valley to strip the verse result/intent and
        // report/inputs from the list read (depth stays on /kumbayas/runs/{id}).
        // Measured live 13 Nov 2026: the plain list shipped 3.98MB and took
        // 14.3s under pool load -- what made the board unreadable in this app.
        // Backends that don't know the param ignore it, so this stays safe
        // against every valley. (Father 13 Nov 2026: "you can't even look to
        // see what jobs are in the valley now.")
        let resp = self
            .get("/kumbayas/runs?lite=1")
            .await
            .map_err(|e| format!("The runs: {e}"))?;
        resp.json::<Vec<RunSummary>>()
            .await
            .map_err(|e| format!("The runs aren't the shape we expect: {e}"))
    }

    /// The cheap one: /work/stats precomputed counters, made for at-a-glance
    /// surfaces (Father 18 Nov 2026: "the valley section on the overview page
    /// could do with showing some 'at a glance' stats too"). One tiny read;
    /// never the heavy board read - that stays on the Valley page.
    pub async fn work_stats(&self) -> Result<WorkStats, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/work/stats")
            .await
            .map_err(|e| format!("The valley's counters: {e}"))?;
        resp.json::<WorkStats>()
            .await
            .map_err(|e| format!("The counters aren't the shape we expect: {e}"))
    }

    // --- Mission control (Father, 20 Nov 2026, AndruIDE step 3) ---
    //
    // WHY these reads and not one fat endpoint: the strip above the Valley
    // board must not pull the 5.5MB board or the 3.98MB run list, and it must
    // never derive a number the valley already knows. /work/stats is
    // 0.2KB/17ms, live-capacity a few KB, and the health read is one run's
    // verses. The day's lesson: a client-side rate priced a $2.92 day at
    // $10.69, so cost, verdict and basis all come from here.

    /// Live capacity: the pool, the slots, and today's burn with its basis.
    pub async fn live_capacity(&self) -> Result<LiveCapacity, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/work/live-capacity")
            .await
            .map_err(|e| format!("The capacity: {e}"))?;
        resp.json::<LiveCapacity>()
            .await
            .map_err(|e| format!("The capacity isn't the shape we expect: {e}"))
    }

    /// Would a kick work right now, and why not? `GET /work/{id}/run-preflight`
    /// changes nothing (the kick itself writes status=PENDING before it checks
    /// drain and pause, so the command bar asks this first and acts second).
    pub async fn run_preflight(&self, item_id: &str) -> Result<RunPreflight, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get(&format!("/work/{item_id}/run-preflight"))
            .await
            .map_err(|e| format!("The preflight: {e}"))?;
        resp.json::<RunPreflight>()
            .await
            .map_err(|e| format!("The preflight isn't the shape we expect: {e}"))
    }

    /// One run's health: working, stalled or finished, decided by the valley
    /// from the run's own verse timestamps and kinds (never an LLM judging
    /// itself, and never this app guessing).
    pub async fn run_health(&self, run_id: &str) -> Result<RunHealth, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get(&format!("/kumbayas/runs/{run_id}/health"))
            .await
            .map_err(|e| format!("The health: {e}"))?;
        resp.json::<RunHealth>()
            .await
            .map_err(|e| format!("The health isn't the shape we expect: {e}"))
    }

    // --- Triage console actions (Father, 21 Nov 2026: "the triage console and
    // the teach lane are next") ---
    //
    // WHY these four and not a fat "triage" endpoint: each is the operator
    // action Andrew already publishes, called with the valley's own words as
    // the answer. The page reads before it writes (preflight for kicks,
    // evidence before requeue/stop), and nothing here invents a state the
    // board does not have.

    /// Requeue a stuck item: `PATCH /work/{id}` with `status=pending`. The note
    /// carries who asked, so the board keeps the story instead of a bare status
    /// flip. This is the honest alternative to a kick when the operator has
    /// read the evidence and wants the item back in the queue.
    pub async fn requeue_item(&self, item_id: &str, note: &str) -> Result<ItemDetail, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = serde_json::json!({ "status": "pending", "note": note });
        let mut url = self.url_for(&format!("/work/{item_id}"));
        let mut resp = self
            .auth(self.http.patch(&url).json(&body))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&format!("/work/{item_id}"));
            resp = self
                .auth(self.http.patch(&url).json(&body))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map_err(|e| format!("The requeue failed: {e}"))?
            .json::<ItemDetail>()
            .await
            .map_err(|e| format!("The requeued item isn't the shape we expect: {e}"))
    }

    /// Stop an item: `POST /work/{id}/stop` with the operator's reason. The
    /// board records the receipt; the engine halts at the next verse boundary.
    /// Terminal on purpose - revival is a separate operator act (requeue).
    pub async fn stop_item(&self, item_id: &str, reason: &str) -> Result<StopOut, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = serde_json::json!({ "reason": reason });
        let mut url = self.url_for(&format!("/work/{item_id}/stop"));
        let mut resp = self
            .auth(self.http.post(&url).json(&body))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&format!("/work/{item_id}/stop"));
            resp = self
                .auth(self.http.post(&url).json(&body))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map_err(|e| format!("The stop failed: {e}"))?
            .json::<StopOut>()
            .await
            .map_err(|e| format!("The stop answer isn't the shape we expect: {e}"))
    }

    /// Investigate an item: `POST /work/{id}/investigate`. The valley gathers
    /// its deterministic telemetry and asks a judge for a healthy / stalled /
    /// dead verdict; that call can take a while because a model answers it.
    pub async fn investigate_item(&self, item_id: &str) -> Result<Investigation, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let mut url = self.url_for(&format!("/work/{item_id}/investigate"));
        let mut resp = self
            .auth(self.http.post(&url))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&format!("/work/{item_id}/investigate"));
            resp = self
                .auth(self.http.post(&url))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map_err(|e| format!("The investigation failed: {e}"))?
            .json::<Investigation>()
            .await
            .map_err(|e| format!("The report isn't the shape we expect: {e}"))
    }

    /// The valley's drain flag (`GET /admin/drain`): the queue takes no new
    /// claims while in-flight work finishes. Cheap, and it explains a whole
    /// class of declined kicks without asking the preflight per item.
    pub async fn drain_state(&self) -> Result<DrainState, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/admin/drain")
            .await
            .map_err(|e| format!("The drain state: {e}"))?;
        resp.json::<DrainState>()
            .await
            .map_err(|e| format!("The drain state isn't the shape we expect: {e}"))
    }

    /// Shadow Rescue receipts (Father, 18 Nov 2026: "It won't be headless if
    /// we have reports on the UI"): what the bundled rescue agent has
    /// triaged lately, already stripped to the lite shape - the valley
    /// drops the heavy telemetry server-side.
    pub async fn rescue_receipts(&self) -> Result<RescueReceipts, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/api/rescue/receipts?limit=12")
            .await
            .map_err(|e| format!("The rescue receipts: {e}"))?;
        resp.json::<RescueReceipts>()
            .await
            .map_err(|e| format!("The receipts aren't the shape we expect: {e}"))
    }

    /// Acknowledges one rescue report: the user has seen it and answered to
    /// its need (Father 19 Nov 2026: "escalate_human clearly should allow
    /// the user to react to the needs of that").
    pub async fn ack_rescue(&self, wake_id: &str) -> Result<(), String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = RescueAckIn::default();
        let path = format!("/api/rescue/receipts/{}/ack", wake_id);
        let mut url = self.url_for(&path);
        let mut resp = self
            .auth(self.http.post(&url).json(&body))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&path);
            resp = self
                .auth(self.http.post(&url).json(&body))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map_err(|e| format!("The acknowledge failed: {e}"))?;
        Ok(())
    }

    /// One work item in full (the item page's detail level).
    pub async fn item(&self, id: &str) -> Result<ItemDetail, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get(&format!("/work/{id}"))
            .await
            .map_err(|e| format!("The item: {e}"))?;
        resp.json::<ItemDetail>()
            .await
            .map_err(|e| format!("The item isn't the shape we expect: {e}"))
    }

    /// Kicks one item now: `POST /work/{id}/run` moves it to the front and
    /// starts a worker instead of waiting for the tick (Father, 20 Nov 2026:
    /// "on the Item work_* page there no way to kick a job now"). The
    /// valley's answer is read whole so the page can say why a kick could
    /// not run (draining / paused), never a blanket success.
    pub async fn kick(&self, id: &str) -> Result<KickOutcome, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let path = format!("/work/{id}/run");
        let mut url = self.url_for(&path);
        let mut resp = self
            .auth(self.http.post(&url))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&path);
            resp = self
                .auth(self.http.post(&url))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map_err(|e| format!("The valley answered {e}"))?
            .json::<KickOutcome>()
            .await
            .map_err(|e| format!("The kick answer isn't the shape we expect: {e}"))
    }

    // --- The teach lane (Father, 21 Nov 2026: "point at failures and offer
    // suggestions of how we think it should have been handled then andrew can
    // introspect to see why he didn't match and offer to update his beliefs") ---
    //
    // WHY this is two calls and no new ceremony: Andrew already carries
    // `examine_belief` - behaviour in, belief + probe + revised belief out,
    // gated by an apply / note_only / refine checkpoint - and the lessons
    // store is what his prompt actually injects. The lane composes the failure
    // and the operator's expectation into the behaviour input; the ceremony
    // does the introspection; the checkpoint is where a belief may change.

    /// Starts a ceremony by name with inputs: `POST /kumbayas/{name}/run`.
    /// Returns the run record the valley created (an id to watch).
    pub async fn run_kumbaya(
        &self,
        name: &str,
        inputs: serde_json::Value,
    ) -> Result<StartedRun, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = serde_json::json!({ "inputs": inputs, "autonomous": false });
        let mut url = self.url_for(&format!("/kumbayas/{name}/run"));
        let mut resp = self
            .auth(self.http.post(&url).json(&body))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach Andrew at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&format!("/kumbayas/{name}/run"));
            resp = self
                .auth(self.http.post(&url).json(&body))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach Andrew at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map_err(|e| format!("The ceremony wouldn't start: {e}"))?
            .json::<StartedRun>()
            .await
            .map_err(|e| format!("The run record isn't the shape we expect: {e}"))
    }

    /// What Andrew currently carries as lessons - the store `format_context()`
    /// injects into his prompt. Newest first, capped by the valley.
    pub async fn lessons(&self, limit: usize) -> Result<Vec<Lesson>, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get(&format!("/lessons?limit={limit}"))
            .await
            .map_err(|e| format!("The lessons: {e}"))?;
        resp.json::<Vec<Lesson>>()
            .await
            .map_err(|e| format!("The lessons aren't the shape we expect: {e}"))
    }

    /// Kindling eval rounds: per-target probe records from the last
    /// evaluate_member run (Phase 2.5, work_df974e5cb2 - the coach view reads
    /// eval reports, never intuition). The valley may not expose this yet; the
    /// caller renders that gap honestly instead of inventing data.
    pub async fn kindling_evals(&self) -> Result<Vec<KindlingEval>, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/kindling/evals")
            .await
            .map_err(|e| format!("The kindling eval rounds: {e}"))?;
        resp.json::<Vec<KindlingEval>>()
            .await
            .map_err(|e| format!("The kindling eval rounds aren't the shape we expect: {e}"))
    }

    /// One run's conversation: every verse with what the camper said and
    /// did on the job (the item page's third level).
    pub async fn talk(&self, run_id: &str) -> Result<RunTalk, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get(&format!("/kumbayas/runs/{run_id}"))
            .await
            .map_err(|e| format!("The conversation: {e}"))?;
        resp.json::<RunTalk>()
            .await
            .map_err(|e| format!("The conversation isn't the shape we expect: {e}"))
    }

    /// Answers a waiting checkpoint: POST /kumbayas/runs/{id}/resume with
    /// `{"answer": …}`. (Father, 13 Nov 2026: "what a shame I can't respond
    /// to that needs you work_day_review" — the responder card on the
    /// Campfires and item pages rides this.)
    pub async fn resume(&self, run_id: &str, answer: &str) -> Result<(), String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = serde_json::json!({ "answer": answer });
        let mut url = self.url_for(&format!("/kumbayas/runs/{run_id}/resume"));
        let mut resp = self
            .auth(self.http.post(&url).json(&body))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&format!("/kumbayas/runs/{run_id}/resume"));
            resp = self
                .auth(self.http.post(&url).json(&body))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map(|_| ())
            .map_err(|e| format!("The valley answered {e}"))
    }

    /// Stops a running job: POST /kumbayas/runs/{id}/cancel. The server
    /// cancels the run and requeues its work item if this run owns one
    /// (Father, 12 Nov 2026: "we'll be able to control there those from
    /// the valley too" — the stop rides the Valley board's inline button).
    pub async fn cancel_run(&self, run_id: &str) -> Result<(), String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let mut url = self.url_for(&format!("/kumbayas/runs/{run_id}/cancel"));
        let mut resp = self
            .auth(self.http.post(&url))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&format!("/kumbayas/runs/{run_id}/cancel"));
            resp = self
                .auth(self.http.post(&url))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map(|_| ())
            .map_err(|e| format!("The valley answered {e}"))
    }

    /// Andrew's scheduler: the kicks (cron and interval) that keep the
    /// valley breathing (worker kicks, the eight-hour kick, briefs,
    /// patrols). (Father, 13 Nov 2026: under Schedules, "schedules can be
    /// jobs or can be actual scheduled things like cron jobs and the eight
    /// hour kick and all that sort of thing.")
    pub async fn schedules(&self) -> Result<Vec<ScheduleEntry>, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/schedules")
            .await
            .map_err(|e| format!("The schedules: {e}"))?;
        resp.json::<Vec<ScheduleEntry>>()
            .await
            .map_err(|e| format!("The schedules aren't the shape we expect: {e}"))
    }

    /// Andrew's ceremonies: the kumbayas the songbook carries (GET
    /// /kumbayas; 108 of them live, full detail even in the list). (Father,
    /// 13 Nov 2026: "On the settings prompts page where it says session
    /// actions, we can put our kumbays there. And then they can be observed
    /// and modified if needs be from there.")
    pub async fn kumbayas(&self) -> Result<Vec<KumbayaSummary>, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/kumbayas")
            .await
            .map_err(|e| format!("The ceremonies: {e}"))?;
        resp.json::<Vec<KumbayaSummary>>()
            .await
            .map_err(|e| format!("The ceremonies aren't the shape we expect: {e}"))
    }

    /// One ceremony in full detail (GET /kumbayas/{name}; names are slugs).
    pub async fn kumbaya_raw(&self, name: &str) -> Result<serde_json::Value, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get(&format!("/kumbayas/{name}"))
            .await
            .map_err(|e| format!("The ceremony: {e}"))?;
        resp.json::<serde_json::Value>()
            .await
            .map_err(|e| format!("The ceremony isn't the shape we expect: {e}"))
    }

    /// Save a ceremony: POST /kumbayas is Andrew's songbook save, a proper
    /// upsert (it bumps the version when the definition changes and flips
    /// dependents to outdated). The whole value goes back, unknown fields
    /// and all, so an edit is lossless.
    pub async fn save_kumbaya(&self, value: serde_json::Value) -> Result<(), String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let mut url = self.url_for("/kumbayas");
        let mut resp = self
            .auth(self.http.post(&url).json(&value))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for("/kumbayas");
            resp = self
                .auth(self.http.post(&url).json(&value))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map(|_| ())
            .map_err(|e| format!("The valley answered {e}"))
    }

    /// Retire a ceremony.
    pub async fn delete_kumbaya(&self, name: &str) -> Result<(), String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let mut url = self.url_for(&format!("/kumbayas/{name}"));
        let mut resp = self
            .auth(self.http.delete(&url))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&format!("/kumbayas/{name}"));
            resp = self
                .auth(self.http.delete(&url))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map(|_| ())
            .map_err(|e| format!("The valley answered {e}"))
    }

    /// Andrew's conversations, his side of the chat queue (GET /sessions
    /// returns a bare list; probed live 13 Nov 2026). (Father, 13 Nov 2026:
    /// run Andrew from the machine page like an IDE of his own - a
    /// conversation, and sessions you can manage.)
    pub async fn sessions(&self) -> Result<Vec<SessionRow>, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/sessions")
            .await
            .map_err(|e| format!("The sessions: {e}"))?;
        resp.json::<Vec<SessionRow>>()
            .await
            .map_err(|e| format!("The sessions aren't the shape we expect: {e}"))
    }

    /// One conversation's transcript: Andrew's turns and Dad's.
    ///
    /// WHY a 404 is not an error here (Father, 12 Dec 2026: "cant chat with
    /// andrew-1"): AndruIDE names its own conversation
    /// (`chat:andruide-machine-<machine>`), so the first visit asks about an
    /// id Andrew has never heard of. His GET /sessions/{id} then answers 404
    /// `{"detail":"Session not found"}` (probed live 12 Dec 2026, while
    /// POST /api/chat on the same id answered 200 and made the session). The
    /// page showed that as a red failure where a brand-new conversation
    /// belongs. An empty transcript lets the composer open it with its first
    /// turn, which is the turn that creates it.
    pub async fn read_session(&self, id: &str) -> Result<SessionRead, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let path = format!("/sessions/{}", id.replace(' ', "%20"));
        let mut url = self.url_for(&path);
        let mut resp = self
            .auth(self.http.get(&url))
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(&path);
            resp = self
                .auth(self.http.get(&url))
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| format!("The conversation: {e}"))?;
        session_from(id, status, &body)
    }

    /// Andrew's one-place settings (GET /api/settings; Andrew redacts the
    /// credential keys, so nothing secret rides here). (Father, 18 Nov 2026:
    /// AndruIDE gets the same config page as the webui -- one control place
    /// for the provider and the tier models.)
    pub async fn settings(&self) -> Result<ValleySettings, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/settings")
            .await
            .map_err(|e| format!("Andrew's settings: {e}"))?;
        resp.json::<ValleySettings>()
            .await
            .map_err(|e| format!("Andrew's settings aren't the shape we expect: {e}"))
    }

    /// Saves a patch into Andrew's one place (PUT /api/settings; Andrew keeps
    /// only the keys the patch carries). The answer carries the live model
    /// validation report when the provider or a tier model changed
    /// (Andrew PRs #1528/#1530).
    pub async fn save_settings(
        &self,
        patch: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let mut url = self.url_for("/settings");
        let mut resp = self
            .auth(self.http.put(&url))
            .json(&patch)
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for("/settings");
            resp = self
                .auth(self.http.put(&url))
                .json(&patch)
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        let resp = resp
            .error_for_status()
            .map_err(|e| format!("The valley answered {e}"))?;
        resp.json::<serde_json::Value>()
            .await
            .map_err(|e| format!("The save answer isn't the shape we expect: {e}"))
    }

    // --- The controls and the money line (docs/andruide-status.md items 3 and
    // 4; Father, 12 Dec 2026: "I need to be able to manage andrew full with
    // andruide"). WHY these are reads and writes of Andrew's own levers: each
    // one already exists as GET+PUT and applies at runtime with no restart
    // (Levers work_aef6efeb9d), so the app keeps no copy of a lever. It reads
    // the live value, writes, and reads the readback back.

    /// One request with an optional JSON body, with the same nginx-prefix
    /// self-heal every write above does.
    async fn json_call(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<reqwest::Response, String> {
        let build = |url: &str| {
            let mut req = self.auth(self.http.request(method.clone(), url));
            if let Some(body) = &body {
                req = req.json(body);
            }
            req
        };
        let mut url = self.url_for(path);
        let mut resp = build(&url)
            .send()
            .await
            .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        if self.can_learn() && Self::looks_like_html(&resp) {
            let _ = self.prefix.set("/api".to_string());
            url = self.url_for(path);
            resp = build(&url)
                .send()
                .await
                .map_err(|e| format!("Couldn't reach the valley at {url}: {e}"))?;
        }
        resp.error_for_status()
            .map_err(|e| format!("The valley answered {e}"))
    }

    /// The global work-queue ceiling (`GET /work/pool`).
    pub async fn pool(&self) -> Result<PoolState, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/work/pool")
            .await
            .map_err(|e| format!("The pool: {e}"))?;
        resp.json::<PoolState>()
            .await
            .map_err(|e| format!("The pool isn't the shape we expect: {e}"))
    }

    /// Sets the pool ceiling (`PUT /work/pool`), then reads it back. Andrew
    /// takes 1 to 64; the page checks that first so its message is its own.
    pub async fn set_pool(&self, pool_size: i64) -> Result<PoolState, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = serde_json::json!({ "pool_size": pool_size, "by": "andruide" });
        self.json_call(reqwest::Method::PUT, "/work/pool", Some(body))
            .await
            .map_err(|e| format!("The pool save failed: {e}"))?;
        self.pool().await
    }

    /// The scheduler dispatch ceiling (`GET /work/queue-ceiling`).
    pub async fn queue_ceiling(&self) -> Result<QueueCeiling, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/work/queue-ceiling")
            .await
            .map_err(|e| format!("The dispatch ceiling: {e}"))?;
        resp.json::<QueueCeiling>()
            .await
            .map_err(|e| format!("The dispatch ceiling isn't the shape we expect: {e}"))
    }

    /// Sets the dispatch ceiling (`PUT /work/queue-ceiling`), then reads it back.
    pub async fn set_queue_ceiling(&self, ceiling: i64) -> Result<QueueCeiling, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = serde_json::json!({ "ceiling": ceiling, "by": "andruide" });
        self.json_call(reqwest::Method::PUT, "/work/queue-ceiling", Some(body))
            .await
            .map_err(|e| format!("The dispatch ceiling save failed: {e}"))?;
        self.queue_ceiling().await
    }

    /// The daily spend ceiling and the currency it is kept in
    /// (`GET /work/daily-ceiling`).
    pub async fn daily_ceiling(&self) -> Result<DailyCeiling, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/work/daily-ceiling")
            .await
            .map_err(|e| format!("The daily ceiling: {e}"))?;
        resp.json::<DailyCeiling>()
            .await
            .map_err(|e| format!("The daily ceiling isn't the shape we expect: {e}"))
    }

    /// Sets the daily spend ceiling (`PUT /work/daily-ceiling`), then reads it
    /// back. 0 turns the gate off, which is Andrew's own rule, not this app's.
    pub async fn set_daily_ceiling(&self, ceiling: f64) -> Result<DailyCeiling, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = serde_json::json!({ "ceiling": ceiling, "by": "andruide" });
        self.json_call(reqwest::Method::PUT, "/work/daily-ceiling", Some(body))
            .await
            .map_err(|e| format!("The daily ceiling save failed: {e}"))?;
        self.daily_ceiling().await
    }

    // WHY (Father, 21 Dec 2026, work_79b7721ebe): per-queue Pause and Max
    // concurrent cards. Same discipline as every lever here: read live, write,
    // read the readback back. No app-side copy of state is kept (docs/
    // conventions cited by the WHY header of src/ui/andrew_controls.rs:3).

    /// The lanes and their saved stack and slots (`GET /work/projects`).
    pub async fn list_projects(&self) -> Result<Vec<ProjectListing>, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/work/projects")
            .await
            .map_err(|e| format!("The lanes read: {e}"))?;
        resp.json::<Vec<ProjectListing>>()
            .await
            .map_err(|e| format!("The lanes read isn't the shape we expect: {e}"))
    }

    /// Every lane with its live pause state and saved stack
    /// (`GET /projects`). WHY (work_12aa7b3529, Father 23 Dec 2026): the
    /// board's Pause cards need `paused` for every lane, including
    /// `andrew-internal`; `/work/live-capacity` reports `paused` only for the
    /// lanes that hold worker slots, and drops `andrew-internal` entirely.
    /// `/projects` lists all lanes with their live `paused` flag.
    pub async fn lanes(&self) -> Result<Vec<LaneListing>, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/projects")
            .await
            .map_err(|e| format!("The lanes read: {e}"))?;
        resp.json::<Vec<LaneListing>>()
            .await
            .map_err(|e| format!("The lanes read isn't the shape we expect: {e}"))
    }

    /// Pauses or resumes one lane (`POST /work/projects/{p}/pause`). The
    /// All card loops this over `list_projects()` names — no lane name is
    /// ever cached app-side.
    pub async fn set_pause(&self, project: &str, enabled: bool) -> Result<(), String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let body = serde_json::json!({ "enabled": enabled, "by": "andruide" });
        let path = format!("/work/projects/{project}/pause");
        self.json_call(reqwest::Method::POST, &path, Some(body))
            .await
            .map_err(|e| format!("The pause write failed: {e}"))?;
        Ok(())
    }

    /// Sets a lane's max concurrent as stack mode (`POST /work/projects/{p}/
    /// stack`): one worker by default, 1 + depth when stacked.
    pub async fn set_stack(
        &self,
        project: &str,
        max_concurrent: i64,
    ) -> Result<StackState, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let (enabled, depth) = stack_from_max_concurrent(max_concurrent)?;
        let body = serde_json::json!({ "enabled": enabled, "depth": depth, "by": "andruide" });
        let path = format!("/work/projects/{project}/stack");
        self.json_call(reqwest::Method::POST, &path, Some(body))
            .await
            .map_err(|e| format!("The stack save failed: {e}"))?;
        let listing = self
            .list_projects()
            .await?
            .into_iter()
            .find(|p| p.name == project)
            .ok_or_else(|| format!("Lane '{project}' vanished between write and readback"))?;
        Ok(listing.stack)
    }

    /// Today's money in one small read (`GET /cost/current`, merged as
    /// `andrew/cost_current.py`): today's total, the ceiling and what is left,
    /// and each run's dollars. Never a ledger scan, so it is safe on a poll.
    pub async fn cost_current(&self) -> Result<CostCurrent, String> {
        if !self.configured() {
            return Err(NOT_CONFIGURED.into());
        }
        let resp = self
            .get("/cost/current")
            .await
            .map_err(|e| format!("The cost read: {e}"))?;
        resp.json::<CostCurrent>()
            .await
            .map_err(|e| format!("The cost read isn't the shape we expect: {e}"))
    }
}

/// `stack_from_max_concurrent`: the pure bounds helper behind `set_stack`.
/// A max concurrent of 1 is the default one-worker mode; N > 1 is stack mode
/// with depth N - 1; anything else is refused. The app keeps no lane list of
/// its own — names come from the live valley (Father, 21 Dec 2026).
pub fn stack_from_max_concurrent(n: i64) -> Result<(bool, usize), String> {
    if n < 1 {
        return Err("Max concurrent can't be below 1".to_string());
    }
    if n > 8 {
        return Err(
            "Max concurrent can't be above 8 (stack depth {n} would be 7)"
                .replace("{n}", &n.to_string()),
        );
    }
    Ok((n > 1, (n - 1) as usize))
}

// --- The controls page's shapes (GET/PUT /work/pool, /work/queue-ceiling,
// /work/daily-ceiling) and the money line's (GET /cost/current). Every field
// is defaulted, so an Andrew older or newer than this app still parses and a
// block he could not read shows as absent rather than failing the page.

/// `GET /work/pool`: the global work-queue ceiling and where it came from
/// (`override` after a save, else the configured or default source).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PoolState {
    #[serde(default)]
    pub pool_size: i64,
    #[serde(default)]
    pub source: String,
}

/// `GET /work/queue-ceiling`: the scheduler's dispatch ceiling.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct QueueCeiling {
    #[serde(default)]
    pub work_queue_ceiling: i64,
}
/// `GET /work/projects`: one lane and its saved stack and slots.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProjectListing {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub stack: StackState,
    #[serde(default)]
    pub slots: SlotCount,
}

/// One lane from `GET /projects`: its saved stack and its LIVE pause state
/// (work_12aa7b3529 — the Pause cards read this, never a local cache).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LaneListing {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub stack: StackState,
    #[serde(default)]
    pub paused: bool,
}

/// A lane's saved stack mode: one worker by default, 1 + depth when stacked.
/// `effective()` is the number the Max-concurrent card shows.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StackState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub depth: usize,
}

impl StackState {
    /// The effective max concurrent this lane runs at.
    pub fn effective(&self) -> i64 {
        if self.enabled {
            self.depth as i64 + 1
        } else {
            1
        }
    }
}

/// The slots block of `GET /work/projects` (`{ "count": N }`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SlotCount {
    #[serde(default)]
    pub count: i64,
}

/// `GET /work/daily-ceiling`: the daily spend gate and its currency.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct DailyCeiling {
    #[serde(default)]
    pub ceiling: f64,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub usd_to_gbp_rate: f64,
}

/// `GET /cost/current`: today's money, the ceiling, and each run's dollars.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CostCurrent {
    #[serde(default)]
    pub day: Option<String>,
    #[serde(default)]
    pub ceiling: f64,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub over_ceiling: bool,
    #[serde(default)]
    pub remaining: Option<f64>,
    #[serde(default)]
    pub today: CostToday,
    /// Each running run's own dollars, keyed by run id (defaulted, so an
    /// answer without the map still decodes).
    #[serde(default)]
    pub runs: BTreeMap<String, RunCost>,
}

/// One run's priced cost inside `GET /cost/current`'s per-run map.
// WHY (work_ab2f988301): the strip skips a repaint when the answer is
// unchanged, and it compares the whole map — so the value must be PartialEq.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct RunCost {
    #[serde(default)]
    pub cost_usd: f64,
    #[serde(default)]
    pub cost_basis: String,
}

/// Today's block inside `GET /cost/current`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CostToday {
    /// What the day was charged, in USD.
    #[serde(default)]
    pub cost_usd: f64,
    /// The same money in the currency the ceiling is kept in.
    #[serde(default)]
    pub cost_display: f64,
    /// Where the figure came from (`provider_usage_api`, `rate_table`, ...).
    #[serde(default)]
    pub cost_basis: String,
    #[serde(default)]
    pub calls: i64,
    #[serde(default)]
    pub total_tokens: i64,
    /// Calls Andrew could not price. Counted, never shown as $0.00.
    #[serde(default)]
    pub unpriced_calls: i64,
}

impl CostCurrent {
    /// The line the controls page shows: today against the ceiling, in words.
    /// An off ceiling says so instead of a fake headroom.
    pub fn line(&self) -> String {
        let currency = if self.currency.is_empty() {
            "USD".to_string()
        } else {
            self.currency.clone()
        };
        let today = if self.today.cost_display > 0.0 {
            self.today.cost_display
        } else {
            self.today.cost_usd
        };
        if self.ceiling <= 0.0 {
            return format!("${today:.2} today, no ceiling set");
        }
        match self.remaining {
            Some(left) => format!(
                "${today:.2} of ${:.2} {currency} today · ${left:.2} left",
                self.ceiling
            ),
            None => format!("${today:.2} of ${:.2} {currency} today", self.ceiling),
        }
    }
}

/// Andrew's one-place settings, as `GET /api/settings` reports it. Every
/// field lenient (Andrew ships them all, but the page must render against
/// any honest shape he answers with).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ValleySettings {
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub reasoning_model: Option<String>,
    #[serde(default)]
    pub simple_model: Option<String>,
    #[serde(default)]
    pub intent_model: Option<String>,
    #[serde(default)]
    pub work_model: Option<String>,
}

impl ValleySettings {
    /// Turns the save answer (which may carry `live_model_validation`) into
    /// the one line the settings page shows under the Save button.
    pub fn save_note(answer: &serde_json::Value) -> String {
        let cleared: Vec<String> = answer
            .get("live_model_validation")
            .and_then(|v| v.get("cleared"))
            .and_then(|c| c.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| format!("\"{s}\"")))
                    .collect()
            })
            .unwrap_or_default();
        if cleared.is_empty() {
            "Saved — every tier model checks out against the live catalog.".into()
        } else {
            format!(
                "Saved — Andrew cleared model ids the provider doesn't serve: {}.",
                cleared.join(", ")
            )
        }
    }
}

/// A checkpoint's ask: the question Andrew holds a run on, and the answers
/// it will take ("accept" / "refine" / "skip" on the day review, captured
/// live 13 Nov 2026).
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct CheckpointAsk {
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub options: Vec<String>,
}

/// One of Andrew's conversations in the list (GET /sessions; live shape,
/// probed 13 Nov 2026: session_id, message_count, created_at, last_active,
/// preview, phase, mode).
#[derive(Clone, Debug, Deserialize)]
pub struct SessionRow {
    pub session_id: String,
    #[serde(default)]
    pub message_count: Option<i64>,
    /// Parsed but not shown (the list leads with preview + phase + count).
    #[serde(default)]
    #[allow(dead_code)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub last_active: Option<String>,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub phase: Option<String>,
    /// Parsed but not shown (phase carries the plan/execute split already).
    #[serde(default)]
    #[allow(dead_code)]
    pub mode: Option<String>,
}

/// One turn of a transcript (GET /sessions/{id}; role is user/assistant,
/// content is the text).
#[derive(Clone, Debug, Deserialize)]
pub struct SessionTurn {
    pub role: String,
    pub content: String,
    /// Parsed but not shown (turns read in list order, no clock per turn).
    #[serde(default)]
    #[allow(dead_code)]
    pub timestamp: Option<String>,
    /// WHY (work_8442b857dd): the valley can attach activity to a turn two
    /// ways — inside a `meta` envelope or bare as `turn_activity`. Both must
    /// parse tolerantly (missing, string, or array shapes) or a strict
    /// deserializer drops the whole transcript. Rendered in
    /// src/ui/andrew_chat.rs via super::activity::turn_activity_entries.
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    #[serde(default, rename = "turn_activity")]
    pub turn_activity: Option<serde_json::Value>,
}

/// A transcript: the conversation under one session id.
#[derive(Clone, Debug, Deserialize)]
pub struct SessionRead {
    /// Parsed but not shown (the page is already keyed by the session id).
    #[allow(dead_code)]
    pub session_id: String,
    pub messages: Vec<SessionTurn>,
    /// WHY (work_8442b857dd): transcript-level activity envelope
    /// ({"activity": [...]}) parsed tolerantly; rendered once under the
    /// newest turn by src/ui/andrew_chat.rs.
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
}

/// What a transcript read means. A 404 is a conversation Andrew has not
/// heard of yet — AndruIDE names its own sessions, so that is the normal
/// first visit, not a fault (live probe 12 Dec 2026: GET
/// /api/sessions/chat:andruide-machine-<name> → 404 "Session not found"
/// until the first turn lands).
fn session_from(id: &str, status: reqwest::StatusCode, body: &str) -> Result<SessionRead, String> {
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(SessionRead {
            session_id: id.to_string(),
            messages: Vec::new(),
            meta: None,
        });
    }
    if !status.is_success() {
        return Err(format!(
            "The conversation: The valley answered HTTP status {status}"
        ));
    }
    serde_json::from_str::<SessionRead>(body)
        .map_err(|e| format!("The transcript isn't the shape we expect: {e}"))
}

/// The body of a chat turn.
#[derive(serde::Serialize)]
pub struct ChatIn {
    pub session_id: String,
    pub message: String,
    pub mode: String,
    /// Instructing a camper mid-run (Campfires, Father 12 Nov 2026): Andrew
    /// stops the running turn and listens. False on ordinary chat, so the
    /// field doesn't even go on the wire there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrupt: bool,
    /// What Father said, as a base64 WAV (Father, 12 Dec 2026). Andrew's chat
    /// already transcribes this field — the web UI's mic rides the same one —
    /// so dictation in AndruIDE needs no new endpoint on his side. Empty on a
    /// typed turn, so it doesn't even go on the wire there.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wav_b64: String,
}

/// How many runs want a person right now (a checkpoint holds them).
pub fn need_you(runs: &[RunSummary]) -> usize {
    runs.iter()
        .filter(|r| r.status == "waiting_checkpoint")
        .count()
}

/// The age of a run in seconds, when its stamp parses — feeds the
/// last-hour activity summary (Father, 13 Nov 2026: Activity as "a
/// summary of activity over the last hour for Andrew").
pub fn age_seconds(rfc3339: &str) -> Option<u64> {
    let t = chrono::DateTime::parse_from_rfc3339(rfc3339).ok()?;
    let secs = (chrono::Utc::now() - t.with_timezone(&chrono::Utc)).num_seconds();
    Some(secs.max(0) as u64)
}

/// One entry of Andrew's scheduler (GET /schedules, read live 13 Nov
/// 2026): the kicks that make the valley breathe. The kick history rides
/// `result_history` — skipped at parse time, the Schedules page shows the
/// last one's words only.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ScheduleEntry {
    pub name: String,
    #[serde(default)]
    pub cron: Option<String>,
    #[serde(default)]
    pub interval_seconds: Option<i64>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub next_run: Option<String>,
    #[serde(default)]
    pub last_run_at: Option<String>,
    #[serde(default)]
    pub last_result: Option<ScheduleResult>,
    #[serde(default)]
    pub status: Option<String>,
}

/// `last_result` is an object carrying the kick's outcome in `summary`
/// ("kick accepted: run started on the main loop", read live).
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ScheduleResult {
    #[serde(default)]
    pub summary: Option<String>,
}

/// A ceremony in the songbook's list (GET /kumbayas): its name and the
/// one-liner, with extras tolerated. The full detail (steps, prompts) is
/// fetched per ceremony.
#[derive(Clone, Debug, Deserialize)]
pub struct KumbayaSummary {
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub version: Option<i64>,
    #[serde(default)]
    pub status: Option<String>,
    /// Parsed for completeness (the ceremony list carries them); shown
    /// later in the settings card.
    #[serde(default)]
    #[allow(dead_code)]
    pub kind: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub updated_at: Option<String>,
}

impl ScheduleEntry {
    /// The cadence, human-readable: the cron line, else the interval.
    pub fn cadence(&self) -> Option<String> {
        if let Some(c) = self.cron.as_deref().filter(|c| !c.trim().is_empty()) {
            return Some(c.to_string());
        }
        self.interval_seconds.map(|s| match s {
            n if n % 3600 == 0 => format!("every {}h", n / 3600),
            n if n % 60 == 0 => format!("every {}m", n / 60),
            n => format!("every {n}s"),
        })
    }

    /// What the last kick said (accepted / declined / its own words).
    pub fn last_words(&self) -> Option<&str> {
        self.last_result
            .as_ref()
            .and_then(|r| r.summary.as_deref())
            .filter(|s| !s.trim().is_empty())
    }
}

/// A ceremony run the valley just created (`POST /kumbayas/{name}/run`).
/// Only the id, name and status matter to the teach lane - it watches the
/// run's own detail read for the rest.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StartedRun {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kumbaya: String,
    #[serde(default)]
    pub status: String,
}

/// One target's record from a kindling/member eval round (kindling_eval
/// runner). Shape mirrors the eval record the hub's run_kindling_eval returns;
/// fields the hub omits arrive empty rather than failing the whole round.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct KindlingEval {
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub round: String,
    #[serde(default, rename = "overall")]
    pub overall: Option<f64>,
    #[serde(default)]
    pub passing: Vec<String>,
    #[serde(default)]
    pub failing: Vec<String>,
    #[serde(default)]
    pub error: String,
}

/// One lesson from Andrew's store (`GET /lessons`): what his prompt injects.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Lesson {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub timestamp: f64,
    #[serde(default)]
    pub ceremony: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub source: String,
}

impl Lesson {
    /// How long ago the valley recorded it, in words. A lesson learned today
    /// outranks the same words learned last month; the page says which it is.
    pub fn age(&self) -> String {
        if self.timestamp <= 0.0 {
            return String::new();
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let days = ((now - self.timestamp).max(0.0) / 86400.0) as u64;
        match days {
            0 => "today".into(),
            1 => "yesterday".into(),
            d => format!("{d}d ago"),
        }
    }

    /// A short line naming where this belief came from: its ceremony and
    /// category, when it was learned, plus the id the valley can be asked to
    /// retire.
    pub fn provenance(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.ceremony.trim().is_empty() {
            parts.push(self.ceremony.trim().to_string());
        }
        if !self.category.trim().is_empty() && self.category != "general" {
            parts.push(self.category.trim().to_string());
        }
        if !self.source.trim().is_empty() {
            parts.push(self.source.trim().to_string());
        }
        let age = self.age();
        if !age.is_empty() {
            parts.push(age);
        }
        let mut line = parts.join(" · ");
        if !self.id.trim().is_empty() {
            if !line.is_empty() {
                line.push_str(" · ");
            }
            line.push_str(self.id.trim());
        }
        line
    }
}

/// One verse inside a run, trimmed to what the Run page shows. The heavy
/// fields Andrew sends with each verse (`result`, `intent`) are skipped at
/// parse time, so a 50-run list reads cheap; Torches will read them later.
#[derive(Debug, Clone, Deserialize)]
pub struct VerseLite {
    pub verse: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub tool_name: String,
    /// The ask a checkpoint verse holds the run on; the lite list read
    /// keeps it (the server strips result/intent, not checkpoint), so the
    /// Needs-you card can show the question without a deep read. (Father,
    /// 13 Nov 2026: needs-you should pop up on the Overview.)
    #[serde(default)]
    pub checkpoint: Option<CheckpointAsk>,
}

/// One kumbaya run as `GET /kumbayas/runs` reports it, trimmed like its
/// At-a-glance counters from /work/stats (Father 18 Nov 2026: the overview
/// strip should read the valley without the heavy read). Every field
/// defaults so an older valley without the route degrades to zeros instead
/// of failing the surface.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct WorkStats {
    // The revision these counts were read from: the same fingerprint the
    // list gate uses, so "the board changed" has one authority. (Mission
    // control step 3, Father 20 Nov 2026: the strip says which board it
    // is describing rather than implying "now".)
    #[serde(default)]
    pub fingerprint: String,
    #[serde(default)]
    pub work: StatCounts,
    #[serde(default)]
    pub runs: RunCounts,
}

/// Work-board counts by status, as the valley itself computes them.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct StatCounts {
    // total/completed ship in the payload (the valley computes the full
    // shape); no surface glances them yet - the strip reads the live subset.
    #[serde(default)]
    #[allow(dead_code)]
    pub total: usize,
    #[serde(default)]
    pub pending: usize,
    #[serde(default)]
    pub running: usize,
    #[serde(default)]
    pub blocked: usize,
    #[serde(default)]
    pub failed: usize,
    #[serde(default)]
    #[allow(dead_code)]
    pub completed: usize,
    #[serde(default)]
    pub done_today: usize,
}

/// Campfire-run counts by status (waiting_checkpoint reads as needs_you on
/// the valley side).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct RunCounts {
    #[serde(default)]
    pub needs_you: usize,
    #[serde(default)]
    pub running: usize,
    // Completed/failed campfire tallies ship in the payload; the attention
    // card already owns those stories on the Overview.
    #[serde(default)]
    #[allow(dead_code)]
    pub completed: usize,
    #[serde(default)]
    #[allow(dead_code)]
    pub failed: usize,
}

// --- Mission control's shapes (GET /work/live-capacity and
// /kumbayas/runs/{id}/health). Every field is defaulted: a valley older or
// newer than this app still parses, and a block the valley could not read
// shows as absent rather than failing the strip.

/// `GET /work/live-capacity`: the live worker picture and the burn block.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LiveCapacity {
    #[serde(default)]
    pub pool_size: usize,
    #[serde(default)]
    pub slots: Vec<CapacitySlot>,
    /// A valley whose burn readback failed sends `{}`; this stays empty.
    #[serde(default)]
    pub burn: Burn,
}

impl LiveCapacity {
    /// The slots holding work right now (the strip's "2/3 busy").
    pub fn busy_slots(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.running.as_deref().is_some_and(|r| !r.is_empty()))
            .count()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CapacitySlot {
    // WHY (work_79b7721ebe): the FILTERS cards read the lane's live pause
    // state from this strip, never from a local cache.
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub paused: Option<bool>,
    /// The item the slot holds; null when idle.
    #[serde(default)]
    pub running: Option<String>,
}

/// Today's burn, exactly as the valley reports it. `cost_basis` is never
/// inferred here: `provider_usage_api` is the provider's own bill,
/// `rate_table` an estimate from published rates (Father, 20 Nov 2026).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Burn {
    #[serde(default)]
    pub total_calls: Option<i64>,
    #[serde(default)]
    pub cost_usd: f64,
    #[serde(default)]
    pub cost_basis: Option<String>,
    #[serde(default)]
    pub cash_usd: Option<f64>,
    #[serde(default)]
    pub allowance: Option<Allowance>,
    #[serde(default)]
    pub provider_tokens: Option<ProviderTokens>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Allowance {
    #[serde(default)]
    pub included_balance_usd: Option<f64>,
    #[serde(default)]
    pub included_allowance_usd: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProviderTokens {
    #[serde(default)]
    pub total: i64,
}

/// `GET /work/{id}/run-preflight`: what a kick would do, and why not.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RunPreflight {
    #[serde(default)]
    pub item_id: String,
    /// `claimable` | `running` | `draining` | `paused` | `completed` | `retired`.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub claimable: bool,
    #[serde(default)]
    pub reason: String,
    /// The item carries a claim from a run that is already over.
    #[serde(default)]
    pub stale_claim: bool,
    #[serde(default)]
    pub warning: Option<String>,
}

/// `GET /kumbayas/runs/{id}/health`: the valley's deterministic verdict.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RunHealth {
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub kumbaya: String,
    /// `working` | `stalled` | `finished` - the server's word, shown as given.
    #[serde(default)]
    pub verdict: String,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub verses_total: i64,
    #[serde(default)]
    pub verses_done: i64,
    #[serde(default)]
    pub current_verse: String,
    #[serde(default)]
    pub tool_verses: i64,
    #[serde(default)]
    pub verses_since_tool: i64,
    #[serde(default)]
    pub llm_calls: i64,
    #[serde(default)]
    pub since_last_verse_seconds: Option<f64>,
    #[serde(default)]
    pub steps_done_of_estimate: Option<String>,
    #[serde(default)]
    pub usage: RunHealthUsage,
}

/// The run's own priced usage (provider counts, credited at the router).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RunHealthUsage {
    #[serde(default)]
    pub total_tokens: i64,
    #[serde(default)]
    pub cost_usd: f64,
    #[serde(default)]
    pub cost_basis: String,
}

/// Shadow Rescue receipts, as `/api/rescue/receipts` reports them (Father,
/// 18 Nov 2026: "It won't be headless if we have reports on the UI").
/// Everything defaults so an older valley without the endpoint degrades to
/// an empty list instead of failing the card.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct RescueReceipts {
    // The valley's ok flag ships in the payload; an empty card already
    // covers the "nothing to show" story.
    #[serde(default)]
    #[allow(dead_code)]
    pub ok: bool,
    #[serde(default)]
    pub receipts: Vec<RescueReceipt>,
}

/// One rescue receipt, lite: the valley truncates the judgment text and
/// strips the telemetry before this ever reaches the app (PR #1535).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct RescueReceipt {
    #[serde(default)]
    #[allow(dead_code)]
    pub ts: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub wake_id: String,
    #[serde(default)]
    pub item_id: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub mode: String,
    // Claimed/acted ship now; the drill-down will read them when a receipt
    // can be opened in full.
    #[serde(default)]
    #[allow(dead_code)]
    pub claimed: bool,
    #[serde(default)]
    #[allow(dead_code)]
    pub acted: bool,
    // The agent's proposal - or, on a blind run, its judgment error rides
    // through this slot so failures show as their own kind of report.
    #[serde(default)]
    pub proposal: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub cause_belief: String,
    #[serde(default)]
    pub speak_to_andrew: String,
    #[serde(default)]
    pub confidence: Option<f64>,
    // Father 19 Nov 2026: "those rescue reports have no clickable actions" -
    // the acknowledge stamp rides back so the card can mark what he's seen.
    #[serde(default)]
    pub acked: Option<bool>,
}

/// Body of the acknowledge call - the note is optional on the valley, so
/// a bare note ships.
#[derive(Debug, Clone, Serialize, Default)]
pub struct RescueAckIn {
    pub note: String,
}

/// Deserialize a `null` string field as `None` (serde(default) alone treats
/// null as an error for String targets - Father 18 Nov 2026 runs decode).
fn null_to_none<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?)
}

/// verses. `session_id` names the camper driving it ("chat:worker_kick"),
/// the verses say where the run has got to.
#[derive(Debug, Clone, Deserialize)]
pub struct RunSummary {
    pub id: String,
    #[serde(default)]
    pub kumbaya: String,
    #[serde(default)]
    pub status: String,
    // Father 18 Nov 2026: the live valley sends `session_id: null` on some
    // runs; serde(default) covers a missing key but not a null one, and the
    // null blew the whole runs decode. Option rides either shape.
    #[serde(default, deserialize_with = "null_to_none")]
    pub session_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
    // Kept for the drill-down once Torches reads verses' results too; until
    // then reading it trips dead-code, hence the allow.
    #[allow(dead_code)]
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub verses: Vec<VerseLite>,
}

impl RunSummary {
    /// The camper driving this run: the first segment of the session id
    /// ("chat:worker_kick" → "worker_kick"); the page reads a blank one as
    /// "valley".
    pub fn camper(&self) -> &str {
        let id = self.session_id.as_deref().unwrap_or("").trim();
        let after = id
            .split_once(':')
            .map(|(_, tail)| tail.trim())
            .unwrap_or("");
        if after.is_empty() { id } else { after }
    }

    /// The verse in progress: the first one running (a checkpoint verse
    /// runs while it waits for the operator, so this covers that too).
    pub fn current_verse(&self) -> Option<&VerseLite> {
        self.verses.iter().find(|v| v.status == "running")
    }

    /// How far the run has got: the verses passed over or finished.
    pub fn settled_verses(&self) -> usize {
        self.verses
            .iter()
            .filter(|v| matches!(v.status.as_str(), "completed" | "skipped" | "failed"))
            .count()
    }

    /// The ask this run waits on (its newest checkpoint verse that carries
    /// one) — the Needs-you cards read the question from here.
    pub fn waiting_ask(&self) -> Option<&CheckpointAsk> {
        self.verses.iter().rev().find_map(|v| v.checkpoint.as_ref())
    }
}

/// The order rows show in: what needs the operator first, then what's
/// running, then failed, then everything else — each band newest first.
pub fn order_runs(runs: &mut [RunSummary]) {
    runs.sort_by(|a, b| {
        band(a.status.as_str())
            .cmp(&band(b.status.as_str()))
            .then_with(|| b.created_at.cmp(&a.created_at))
    });
}

fn band(status: &str) -> u8 {
    match status {
        "waiting_checkpoint" => 0,
        "running" => 1,
        "failed" => 2,
        _ => 3,
    }
}

/// Runs grouped by camper, keeping the order `order_runs` left them in; a
/// camper sits where its best-ranked run sits.
pub fn group_by_camper(runs: &[RunSummary]) -> Vec<(String, Vec<&RunSummary>)> {
    let mut groups: Vec<(String, Vec<&RunSummary>)> = Vec::new();
    for run in runs {
        let camper = run.camper();
        let camper = if camper.is_empty() { "valley" } else { camper };
        if let Some(group) = groups.iter_mut().find(|(name, _)| name == camper) {
            group.1.push(run);
        } else {
            groups.push((camper.to_string(), vec![run]));
        }
    }
    groups
}

/// "just now" / "3m" / "1h 04m" since an RFC-3339 timestamp.
pub fn age_text(rfc3339: &str) -> Option<String> {
    let at = chrono::DateTime::parse_from_rfc3339(rfc3339).ok()?;
    let secs = chrono::Utc::now()
        .signed_duration_since(at.with_timezone(&chrono::Utc))
        .num_seconds()
        .max(0);
    Some(if secs < 60 {
        "just now".into()
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    })
}

/// Andrew's chat reply.
#[derive(Debug, Deserialize)]
pub struct ChatOut {
    #[serde(default)]
    pub reply: String,
    /// The specialist-team task graph an execute turn returns (plan turns
    /// carry none). Lenient on shape: Andrew's node field names have
    /// varied across turns, so every field is aliased and optional.
    #[serde(default)]
    pub state_graph: Option<Vec<ChatNode>>,
    /// The model that answered this turn (ChatResponse.model). WHY (F10,
    /// docs/ui-scan-20261212.md): the chat footer shows the facts the
    /// valley already sends.
    #[serde(default)]
    pub model: Option<String>,
    /// How long the turn took, in milliseconds (ChatResponse.duration_ms).
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

impl ChatOut {
    /// The reply text, with the empty-answer fallback the UI expects.
    pub fn reply_text(&self) -> String {
        let reply = self.reply.trim().to_string();
        if reply.is_empty() {
            "Andrew didn't answer.".to_string()
        } else {
            reply
        }
    }

    /// The task graph when this turn carries a real one.
    pub fn graph(&self) -> &[ChatNode] {
        self.state_graph.as_deref().unwrap_or(&[])
    }
}

/// One node of an execute turn's task graph (Andrew's `state_graph`): a
/// stage he works through and how far it got. Field names differ across
/// turns, so each is optional and aliased.
#[derive(Debug, Clone, Deserialize)]
pub struct ChatNode {
    #[serde(default, alias = "name", alias = "label")]
    pub title: String,
    #[serde(default, alias = "state", alias = "stage")]
    pub status: String,
}

/// One verse of a run's conversation: its name and what the camper said
/// and did on it (Andrew sends the full `result` per verse; the item
/// page caps how much of it it draws).
#[derive(Debug, Clone, Deserialize)]
pub struct VerseTalk {
    pub verse: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub checkpoint: Option<CheckpointAsk>,
    /// His own stated intent for this verse — the run detail's `intent`, which
    /// `?lite=1` strips. This is the "when I did this, what was I thinking"
    /// trace the Teach lane shows and hands back to the ceremony: recorded at
    /// the time, never reconstructed after the fact. (Father, 21 Nov 2026.)
    #[serde(default)]
    pub intent: String,
}

impl VerseTalk {
    /// What the camper said on this verse: its result, or its error, or
    /// nothing (a pending verse hasn't spoken yet). Kept whole; the page
    /// decides how much to draw.
    pub fn said(&self) -> Option<&str> {
        self.result
            .as_deref()
            .filter(|s| !s.is_empty())
            .or(self.error.as_deref().filter(|s| !s.is_empty()))
    }
}

/// One run's conversation in full, as `GET /kumbayas/runs/{id}` reports it.
#[derive(Debug, Clone, Deserialize)]
pub struct RunTalk {
    // Parsed for completeness; the page shows status, kumbaya and verses
    // (created_at joins the header when a running-since line is wanted).
    #[serde(default)]
    #[allow(dead_code)]
    pub id: String,
    #[serde(default)]
    pub kumbaya: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub created_at: String,
    /// The ceremony version this run sang, and the run's own review/report.
    /// Both are stripped from `?lite=1`; only the detail read carries them.
    /// The Teach lane compares the run's version against the saved ceremony so
    /// a stale definition is named instead of passed off as what he read.
    #[serde(default)]
    pub version: u64,
    #[serde(default)]
    pub report: String,
    #[serde(default)]
    pub verses: Vec<VerseTalk>,
}

impl RunTalk {
    /// The ask this conversation's run waits on (its newest checkpoint
    /// verse that carries one) — the item page's responder card reads it
    /// from here.
    pub fn waiting_ask(&self) -> Option<&CheckpointAsk> {
        self.verses.iter().rev().find_map(|v| v.checkpoint.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stack_bounds_and_lane_parsing() {
        // work_79b7721ebe: max-concurrent bounds and lane handling.
        assert!(stack_from_max_concurrent(0).is_err());
        assert!(stack_from_max_concurrent(9).is_err());
        assert_eq!(stack_from_max_concurrent(1).unwrap(), (false, 0));
        assert_eq!(stack_from_max_concurrent(4).unwrap(), (true, 3));
        assert_eq!(stack_from_max_concurrent(8).unwrap(), (true, 7));
        let lanes: Vec<ProjectListing> = serde_json::from_str(
            r#"[
            {"name":"andrew"},
            {"name":"andrew-internal","stack":{"enabled":true,"depth":2},"slots":{"count":2}}
        ]"#,
        )
        .expect("lanes");
        assert_eq!(lanes.len(), 2);
        assert_eq!(lanes[0].stack.effective(), 1);
        assert_eq!(lanes[1].stack.effective(), 3);
        assert_eq!(lanes[1].slots.count, 2);
    }

    /// A trimmed slice of the real `GET /kumbayas/runs` answer, captured
    /// live on 11 Nov 2026 (heavy fields included on purpose: they must be
    /// skipped at parse time, and a verse may report `pending`).
    const FIXTURE: &str = r##"[
        {"id": "r-empty", "kumbaya": "work_board_worker", "version": 6,
         "inputs": {"_drift_contract": "Ceremony: work_board_worker", "no_work": true},
         "status": "completed",
         "verses": [
             {"verse": "pick_item", "kind": "mcp_tool", "status": "completed",
              "result": "(no pending work items)", "checkpoint": null, "error": "",
              "attempts": 1, "started_at": "2026-11-11T23:02:11.499331Z",
              "finished_at": "2026-11-11T23:02:14.337430Z", "intent": "",
              "tool_name": "work_next", "process_name": ""},
             {"verse": "gate", "kind": "mcp_tool", "status": "completed",
              "result": "EMPTY_QUEUE", "tool_name": "work_next"},
             {"verse": "all_done", "kind": "report", "status": "completed",
              "result": "# Work board worker run complete", "tool_name": ""}
         ],
         "report": "Per-verse contract review: pick_item in tune, gate in tune.",
         "scheduled_job_id": null, "autonomous": true, "session_id": "chat:worker_kick",
         "created_at": "2026-11-11T23:02:11.498243Z",
         "finished_at": "2026-11-11T23:02:36.733484Z",
         "rating": null, "drift_streak": 0, "waste_llm_calls": 1},
        {"id": "r-waiting", "kumbaya": "work_board_worker", "status": "waiting_checkpoint",
         "verses": [
             {"verse": "execute_build.implement", "kind": "agent", "status": "completed", "tool_name": ""},
             {"verse": "checkpoint_review", "kind": "checkpoint", "status": "running", "tool_name": ""}
         ],
         "session_id": "chat:worker_kick", "created_at": "2026-11-11T23:05:00.000000Z"},
        {"id": "r-running", "kumbaya": "self_wake_watchdog", "status": "running",
         "verses": [
             {"verse": "look", "kind": "agent", "status": "completed", "tool_name": ""},
             {"verse": "act", "kind": "mcp_tool", "status": "running", "tool_name": "work_next"},
             {"verse": "tell", "kind": "report", "status": "pending", "tool_name": ""}
         ],
         "session_id": "scheduler:tell", "created_at": "2026-11-11T23:04:00.000000Z"},
        {"id": "r-nonull", "kumbaya": "work_board_worker", "status": "completed",
         "session_id": null, "created_at": "2026-11-11T23:06:00.000000Z"}
    ]"##;

    fn parsed() -> Vec<RunSummary> {
        serde_json::from_str(FIXTURE).expect("the live run list shape parses")
    }

    #[test]
    fn parses_live_list_and_skips_heavy_fields() {
        let runs = parsed();
        assert_eq!(runs.len(), 4);
        assert_eq!(runs[0].id, "r-empty");
        assert_eq!(runs[0].kumbaya, "work_board_worker");
        assert_eq!(runs[0].session_id.as_deref(), Some("chat:worker_kick"));
        assert_eq!(runs[0].status, "completed");
        assert_eq!(runs[0].verses.len(), 3);
        assert_eq!(runs[0].verses[1].tool_name, "work_next");
    }

    // Father 18 Nov 2026: two live runs ship `session_id: null`; a plain
    // String with serde(default) rejects null and the whole list blew up.
    #[test]
    fn a_null_session_id_decodes() {
        let runs = parsed();
        assert_eq!(runs[3].id, "r-nonull");
        assert_eq!(runs[3].session_id, None);
        assert_eq!(runs[3].camper(), "");
    }

    #[test]
    fn current_verse_finds_the_running_one() {
        let runs = parsed();
        assert_eq!(runs[2].current_verse().expect("running verse").verse, "act");
        assert!(runs[0].current_verse().is_none(), "a finished run has none");
    }

    #[test]
    fn settled_verses_leaves_running_and_pending_out() {
        let runs = parsed();
        assert_eq!(runs[2].settled_verses(), 1);
        assert_eq!(runs[0].settled_verses(), 3);
    }

    #[test]
    fn campers_split_from_the_session_id() {
        assert_eq!(runs_camper("chat:worker_kick"), "worker_kick");
        assert_eq!(runs_camper("scheduler:tell"), "tell");
        assert_eq!(runs_camper("plain-id"), "plain-id");
        assert_eq!(runs_camper("  "), "");
    }

    fn runs_camper(session_id: &str) -> String {
        let run = RunSummary {
            id: "x".into(),
            kumbaya: "k".into(),
            status: "running".into(),
            session_id: Some(session_id.into()),
            created_at: String::new(),
            finished_at: None,
            verses: Vec::new(),
        };
        run.camper().to_string()
    }

    #[test]
    fn order_puts_needs_you_then_running_then_the_rest_newest_first() {
        let mut runs = parsed();
        runs.reverse();
        order_runs(&mut runs);
        let ids: Vec<&str> = runs.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["r-waiting", "r-running", "r-nonull", "r-empty"]);
    }

    #[test]
    fn groups_by_camper_keeping_the_order() {
        let mut runs = parsed();
        order_runs(&mut runs);
        let groups = group_by_camper(&runs);
        let names: Vec<&str> = groups.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["worker_kick", "tell", "valley"]);
        assert_eq!(
            groups[0].1.len(),
            2,
            "worker_kick owns its waiting and finished runs"
        );
        assert_eq!(
            groups[0].1[0].id, "r-waiting",
            "a camper's own rows stay in urgency order"
        );
    }

    #[test]
    fn need_you_counts_the_checkpoints() {
        assert_eq!(need_you(&parsed()), 1);
        assert_eq!(need_you(&[]), 0);
    }

    #[test]
    fn age_text_formats_and_refuses_junk() {
        assert_eq!(age_text("not a date"), None);
        assert!(
            age_text("2020-01-01T00:00:00Z")
                .is_some_and(|t| t.ends_with('m') || t.ends_with("now"))
        );
    }

    #[test]
    fn join_parses_the_scheme_form() {
        let invite = "andruide://join?base=http%3A%2F%2F172.18.144.1%3A8001%2Fapi&user=mykibbert&password=op%20en%2Bz";
        let join = parse_join(invite).expect("a well-formed invite parses");
        assert_eq!(join.base, "http://172.18.144.1:8001/api");
        assert_eq!(join.user, "mykibbert");
        assert_eq!(
            join.password, "op en+z",
            "space and plus decode, trailing slash trimmed off base"
        );
    }

    #[test]
    fn join_takes_a_bare_base_url() {
        let join =
            parse_join("http://192.168.1.50:8105/").expect("a bare base joins with no credentials");
        assert_eq!(join.base, "http://192.168.1.50:8105");
        assert!(join.user.is_empty() && join.password.is_empty());
    }

    #[test]
    fn join_refuses_what_is_not_an_invite() {
        assert!(parse_join("").is_none());
        assert!(parse_join("junk").is_none());
        assert!(parse_join("andruide://join").is_none(), "no query, no base");
        assert!(
            parse_join("andruide://join?user=x").is_none(),
            "a base is required"
        );
    }

    /// A trimmed slice of the real `GET /work/{id}` answer, captured live
    /// on 12 Nov 2026 (extra fields included on purpose: serde must ignore
    /// them, and empty strings AND nulls read as none).
    const ITEM_FIXTURE: &str = r##"{
        "id": "work_ab12cd34ef", "title": "One-list routine taxonomy",
        "description": "Render schedules, todos and ceremonies through ONE presentation function.\n\nSecond paragraph of the spec.",
        "project": "andrew", "item_class": "work", "status": "running",
        "priority": 20, "run_now": false, "start_after": null,
        "deliverable_paths": [],
        "progress_log": ["[2026-11-11 21:00] claimed by worker", "[2026-11-11 21:02] plan landed"],
        "created_at": "2026-11-11T20:41:00.000000Z",
        "started_at": "2026-11-11T21:00:59.000000Z",
        "completed_at": null, "work_seconds": 40, "work_started_at": "2026-11-11",
        "error": "",
        "claim_run_id": "f7f19b49-3878-47c9-a0f3-bf635c13c10d",
        "fail_count": 0, "mint_count": 0, "research_findings": "",
        "worktree_path": "", "estimate_steps": 0, "staged": [], "stages": [],
        "stage_index": 0, "repair_passes": 0, "judge_stop": false,
        "stop_requested": false, "guidance": [], "guidance_read_index": 0
    }"##;

    #[test]
    fn parses_item_detail_and_ignores_the_rest() {
        let item: ItemDetail =
            serde_json::from_str(ITEM_FIXTURE).expect("the live item shape parses");
        assert_eq!(item.title, "One-list routine taxonomy");
        assert_eq!(item.status, "running");
        assert_eq!(item.priority, 20);
        assert!(item.progress_log.len() == 2 && item.failed_text().is_none());
        assert_eq!(
            item.claim_run(),
            Some("f7f19b49-3878-47c9-a0f3-bf635c13c10d")
        );
        assert_eq!(item.recent_log(1), ["[2026-11-11 21:02] plan landed"]);
    }

    /// The null form the detail bodies actually send (7 of 8 probed on
    /// 12 Nov 2026, Father m1593): one null field must not kill the decode.
    #[test]
    fn error_null_reads_as_none() {
        let item: ItemDetail =
            serde_json::from_str(r#"{"id":"work_null","title":"t","error":null,"priority":3}"#)
                .expect("a null error parses");
        assert!(item.failed_text().is_none());
        assert_eq!(item.description, "");
        assert_eq!(item.claim_run(), None);
    }

    #[test]
    fn empty_claim_and_error_read_as_none() {
        let item: ItemDetail = serde_json::from_str("{\"id\":\"x\",\"title\":\"t\"}")
            .expect("a bare item object parses");
        assert_eq!(item.claim_run(), None);
        assert!(item.failed_text().is_none());
        assert!(item.progress_log.is_empty());
    }

    /// The run-now answers, as `POST /work/{id}/run` sends them: a kick, a
    /// queued defer, and a drain decline (the only form with a reason).
    #[test]
    fn parses_the_kick_answers() {
        let kicked: KickOutcome =
            serde_json::from_str(r#"{"kicked": true, "state": "kicked"}"#).expect("a kick parses");
        assert!(kicked.kicked);
        assert!(kicked.message().starts_with("Kicked"));

        let queued: KickOutcome = serde_json::from_str(
            r#"{"kicked": false, "state": "queued", "reason": "worker already active; item queued"}"#,
        )
        .expect("a queued answer parses");
        assert!(!queued.kicked);
        assert!(queued.message().contains("Queued"));

        let draining: KickOutcome = serde_json::from_str(
            r#"{"kicked": false, "state": "draining", "reason": "drain mode active - no new work claims until drain is cancelled"}"#,
        )
        .expect("a drain decline parses");
        assert!(draining.message().contains("drain mode active"));
    }

    /// A trimmed slice of the real `GET /kumbayas/runs/{id}` answer, captured
    /// live on 12 Nov 2026 (a verse may say nothing yet, and its result can
    /// be long: the page caps the drawing, the client keeps it whole).
    const TALK_FIXTURE: &str = r##"{
        "id": "f7f19b49-3878-47c9-a0f3-bf635c13c10d",
        "kumbaya": "work_board_worker", "version": 6,
        "inputs": {"_claim_run_id": "f7f19b49"},
        "status": "running",
        "verses": [
            {"verse": "pick_item", "kind": "mcp_tool", "status": "completed",
             "result": "{\"id\": \"work_ab12cd34ef\", \"title\": \"One-list routine taxonomy\"}",
             "error": "", "tool_name": "work_next"},
            {"verse": "execute_build.implement", "kind": "agent", "status": "running",
             "result": null, "error": ""},
            {"verse": "checkpoint_review", "kind": "checkpoint", "status": "pending",
             "result": null}
        ],
        "report": "", "autonomous": true, "session_id": "chat:worker_kick",
        "created_at": "2026-11-11T21:00:59.000000Z",
        "updated_at": "2026-11-11T21:04:00.000000Z", "finished_at": null,
        "rating": null, "drift_streak": 0
    }"##;

    #[test]
    fn parses_the_conversation_and_finds_what_was_said() {
        let talk: RunTalk = serde_json::from_str(TALK_FIXTURE).expect("the live run shape parses");
        assert_eq!(talk.id, "f7f19b49-3878-47c9-a0f3-bf635c13c10d");
        assert_eq!(talk.kumbaya, "work_board_worker");
        assert_eq!(talk.verses.len(), 3);
        let said = talk.verses[0]
            .said()
            .expect("the pick verse said something");
        assert!(said.contains("\"title\": \"One-list routine taxonomy\""));
        assert!(
            talk.verses[1].said().is_none(),
            "a running verse hasn't spoken yet"
        );
        assert!(
            talk.verses[2].said().is_none(),
            "a pending verse hasn't spoken yet"
        );
    }

    /// The checkpoint ask travels on both the lite list read and the full
    /// detail read (the day review's ask, captured live 13 Nov 2026:
    /// question plus accept/refine/skip). A checkpoint verse without an
    /// ask still parses, as none.
    #[test]
    fn waiting_ask_carries_the_question_and_options() {
        let runs: Vec<RunSummary> = serde_json::from_str(
            r#"[{"id":"r-ask","kumbaya":"work_day_review","status":"waiting_checkpoint",
                 "session_id":"scheduled:work_day_review","created_at":"2026-11-13T15:30:22Z",
                 "verses":[{"verse":"review_checkpoint","kind":"checkpoint","status":"running",
                            "checkpoint":{"question":"Accept the scorecard, request a refine pass, or skip?",
                                          "options":["accept","refine","skip"]}}]}]"#,
        )
        .expect("a run with a checkpoint ask parses");
        let ask = runs[0]
            .waiting_ask()
            .expect("the ask is on the newest checkpoint verse");
        assert_eq!(ask.options, ["accept", "refine", "skip"]);
        assert!(ask.question.contains("Accept the scorecard"));
        let bare: RunSummary = serde_json::from_str(
            r#"{"id":"r-bare","status":"waiting_checkpoint",
                "verses":[{"verse":"review_checkpoint","kind":"checkpoint","status":"running"}]}"#,
        )
        .expect("a checkpoint verse without an ask parses (serde default)");
        assert_eq!(bare.waiting_ask(), None, "missing checkpoint reads as none");
    }

    #[test]
    fn the_detail_conversation_carries_the_ask_too() {
        let talk: RunTalk = serde_json::from_str(
            r#"{"id":"f7f19b49","kumbaya":"work_board_worker","status":"waiting_checkpoint",
                "verses":[{"verse":"review_checkpoint","kind":"checkpoint","status":"pending",
                           "checkpoint":{"question":"Accept the scorecard?","options":["accept"]}}]}"#,
        )
        .expect("the detail run shape parses");
        assert_eq!(
            talk.waiting_ask().expect("the ask").question,
            "Accept the scorecard?"
        );
    }

    /// A trimmed slice of the real `GET /schedules` answer, captured live
    /// on 13 Nov 2026 (the history array rides through untouched: serde
    /// must ignore it). A null `interval_seconds` and a missing
    /// `last_result` both parse, and the kicker cadence renders.
    #[test]
    fn parses_the_scheduler_kicks() {
        let scheds: Vec<ScheduleEntry> = serde_json::from_str(
            r#"[
                {"id":"4a53fd29","name":"work_board_worker_11",
                 "prompt":"Process the next pending item.",
                 "target_campfire":"Andrew","cron":"40-59/20 * * * *",
                 "interval_seconds":null,"run_once":false,"run_at":null,
                 "enabled":true,"skill_to_save":null,"kumbaya_name":"work_board_worker",
                 "kumbaya_inputs":{},"kumbaya_autonomous":true,
                 "created_at":"2026-10-19T14:22:17.964975Z",
                 "last_run_at":"2026-11-12T17:40:44.608050Z",
                 "last_result":{"at":"2026-11-12T17:40:44.607914+00:00",
                                "summary":"(work_board_worker kick accepted: run started on the main loop)"},
                 "result_history":[{"at":"x","summary":"older word that must be ignored"}],
                 "next_run":"2026-11-12T18:40:00Z","status":"active"},
                {"name":"m8_hourly_kick","interval_seconds":28800,"enabled":false,
                 "cron":null}
            ]"#,
        )
        .expect("the live schedules shape parses");
        assert_eq!(scheds.len(), 2);
        assert_eq!(scheds[0].cadence().as_deref(), Some("40-59/20 * * * *"));
        assert_eq!(
            scheds[0]
                .last_result
                .as_ref()
                .and_then(|r| r.summary.as_deref())
                .map(|s| s.contains("kick accepted")),
            Some(true)
        );
        assert_eq!(
            scheds[0].last_words().map(|s| s.contains("accepted")),
            Some(true)
        );
        assert_eq!(scheds[0].next_run.as_deref(), Some("2026-11-12T18:40:00Z"));
        assert_eq!(
            scheds[1].cadence().as_deref(),
            Some("every 8h"),
            "the eight-hour kick reads from its interval"
        );
        assert!(scheds[1].last_words().is_none());
    }

    #[test]
    fn age_seconds_reads_the_stamp_or_admits_it_cannot() {
        assert!(
            age_seconds("2026-01-01T00:00:00.000000Z").is_some(),
            "a past stamp parses"
        );
        assert!(age_seconds("").is_none());
        assert!(age_seconds("not a stamp").is_none());
    }

    const KUMBAYA_FIXTURE: &str = r##"[
  {
    "name": "work_day_review",
    "summary": "The day review: score the day's work.",
    "version": 3,
    "status": "current",
    "kind": "mcp_tool",
    "updated_at": "2026-11-13T09:00:00Z",
    "inputs": {"day": "string"},
    "steps": []
  },
  {
    "name": "self_wake_watchdog",
    "summary": null,
    "version": 1
  }
]"##;

    #[test]
    fn parses_the_ceremony_list() {
        let rows: Vec<KumbayaSummary> = serde_json::from_str(KUMBAYA_FIXTURE).expect("parses");
        assert_eq!(rows.len(), 2, "both ceremonies land");
        assert_eq!(rows[0].name, "work_day_review");
        assert_eq!(
            rows[0].version,
            Some(3),
            "the version reads (int, live probed)"
        );
        assert_eq!(rows[0].status.as_deref(), Some("current"));
        // Sparse rows: only the name is promised.
        assert_eq!(rows[1].name, "self_wake_watchdog");
        assert!(rows[1].summary.is_none());
        assert!(rows[1].kind.is_none());
    }

    const SESSIONS_FIXTURE: &str = r##"[
  {
    "session_id": "scheduled:self_improve (kumbaya)",
    "message_count": 4,
    "created_at": "2026-11-13T09:00:00Z",
    "last_active": "2026-11-13T09:12:00Z",
    "preview": "you returned no result",
    "phase": "discuss",
    "mode": "plan",
    "result_history": [{"at": "2026-11-13T09:12:00Z", "summary": "ignored"}]
  },
  {
    "session_id": "chat:andruide-machine-beelink",
    "message_count": 0,
    "preview": "Andrew is listening."
  }
]"##;

    #[test]
    fn parses_the_conversation_list() {
        let rows: Vec<SessionRow> = serde_json::from_str(SESSIONS_FIXTURE).expect("parses");
        assert_eq!(rows.len(), 2, "both rows land");
        assert_eq!(rows[0].session_id, "scheduled:self_improve (kumbaya)");
        assert_eq!(rows[0].message_count, Some(4));
        assert_eq!(rows[0].phase.as_deref(), Some("discuss"));
        // Extra fields the server carries are ignored, not fatal.
        assert!(rows[0].mode.is_some());
        assert!(rows[1].phase.is_none(), "a sparse row still lands");
        assert_eq!(rows[1].message_count, Some(0));
    }

    const TRANSCRIPT_FIXTURE: &str = r##"{
  "session_id": "chat:andruide-machine-beelink",
  "messages": [
    {
      "role": "user",
      "content": "Morning Andrew - what is on the board?",
      "images": [],
      "timestamp": "2026-11-13T09:00:00Z"
    },
    {
      "role": "assistant",
      "content": "Morning Dad. Eleven things pending, one is waiting on you.",
      "timestamp": "2026-11-13T09:00:04Z",
      "meta": {"duration_ms": 812}
    }
  ]
}"##;

    #[test]
    fn parses_a_transcript_of_his_turns() {
        let read: SessionRead = serde_json::from_str(TRANSCRIPT_FIXTURE).expect("parses");
        assert_eq!(read.session_id, "chat:andruide-machine-beelink");
        assert_eq!(read.messages.len(), 2, "both turns land");
        assert_eq!(read.messages[0].role, "user");
        assert_eq!(read.messages[1].role, "assistant");
        assert!(read.messages[1].content.contains("waiting on you"));
        assert!(
            read.messages[1].timestamp.is_some(),
            "the timestamp rides along"
        );
    }

    #[test]
    fn a_new_conversation_reads_as_empty_not_as_a_failure() {
        // The live answer for a session AndruIDE has not opened yet.
        let read = session_from(
            "chat:andruide-machine-desktop-pivu886",
            reqwest::StatusCode::NOT_FOUND,
            r##"{"detail":"Session not found"}"##,
        )
        .expect("a 404 is a new conversation, not an error");
        assert_eq!(read.session_id, "chat:andruide-machine-desktop-pivu886");
        assert!(read.messages.is_empty(), "no words yet");
    }

    #[test]
    fn a_real_transcript_still_lands_and_a_real_fault_still_shows() {
        let read = session_from(
            "chat:andruide-machine-beelink",
            reqwest::StatusCode::OK,
            TRANSCRIPT_FIXTURE,
        )
        .expect("the live shape parses");
        assert_eq!(read.messages.len(), 2);
        let fault = session_from("x", reqwest::StatusCode::INTERNAL_SERVER_ERROR, "boom")
            .expect_err("a 500 is still a fault");
        assert!(
            fault.contains("500"),
            "the status rides in the message: {fault}"
        );
    }

    // work_8442b857dd: meta.activity and per-turn turn_activity must parse
    // tolerantly — the server may send either shape, and a strict reject
    // would blank whole transcripts (declared-work discipline, live parse).
    #[test]
    fn session_read_accepts_meta_activity_and_turn_activity() {
        let read = session_from(
            "chat:andruide-machine-desktop",
            reqwest::StatusCode::OK,
            r#"{"session_id":"chat:andruide-machine-desktop","meta":{"activity":[{"label":"deploy","status":"running","sequence":3}]},"messages":[{"role":"assistant","content":"working","turn_activity":[{"label":"edit","status":"running","sequence":1}]}]}"#,
        )
        .expect("meta.activity and turn_activity parse");
        let meta = read.meta.expect("the meta block lands");
        // work_8442b857dd: meta / turn_activity stay Option<serde_json::Value>, so the
        // tests index through Value rather than assuming typed activity structs.
        let acts = meta["activity"]
            .as_array()
            .expect("the activity array lands");
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0]["label"], "deploy");
        let turns = read.messages[0]
            .turn_activity
            .as_ref()
            .and_then(|v| v.as_array())
            .expect("turn activity lands");
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0]["status"], "running");
    }

    #[test]
    fn session_turn_accepts_bare_turn_activity() {
        let raw: SessionTurn = serde_json::from_str(r#"{"role":"user","content":"hi","turn_activity":[{"label":"poll","status":"running","sequence":9}]}"#)
            .expect("a bare turn_activity envelope-less turn parses");
        // work_8442b857dd: tolerant Value shape — index, don't deref assumed structs.
        assert_eq!(
            raw.turn_activity
                .as_ref()
                .and_then(|v| v.as_array())
                .expect("array lands")[0]["label"],
            "poll"
        );
    }
}

// ---- work_8ad9febfd6: one source of truth for the fleet count -------------
// Father's spec note (e) / the 7 Dec incident: the strip's "2 running"
// (WorkStats.running_items from /work/stats) and the slots gauge could
// disagree ("0/2 worker slots busy" beside "2 running") because the two
// numbers were derived from DIFFERENT server maps. These helpers pin the
// card count, the gauge, and the lane groups to /work/live-capacity's
// running lists — /work/stats stays for burn/credit numbers only.
//
// Lane grouping today: live-capacity's `running` is the item id only; the
// per-project breakdown the detail page shows comes from the running run
// summaries the strip already holds (`RunSummary.project`). The count
// itself stays live-capacity's map — that is the map the gauge shares.
impl LiveCapacity {
    /// How many jobs are being worked right now. ONE source of truth shared
    /// by the card count and the slots gauge.
    pub fn running_count(&self) -> usize {
        self.busy_slots()
    }
}
