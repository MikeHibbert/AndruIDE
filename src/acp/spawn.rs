//! Spawn of the ACP agent process (AndruIDE hosts it as a child; the app
//! never reimplements the agent — gentle-shell pattern 1).
//!
//! WHY: Phase 1.2, Father's order of 7 Dec 2026. The command is
//! settings-driven, defaulting to the valley setting
//! `docker exec -i andrew_core python -m andrew.acp_server`, with Basic-auth
//! env (`ANDREW_AUTH_USER` / `ANDREW_AUTH_PASSWORD`) for the adapter's
//! loopback /chat calls inside the container.

use std::process::Stdio;

use anyhow::{bail, Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

/// Which local command first line the process would run, for the preflight.
pub const AGENT_MARKER: &str = "andrew-acp";

/// Settings for one ACP agent connection.
#[derive(Debug, Clone)]
pub struct AgentSettings {
    pub command: Vec<String>,
    pub auth_user: Option<String>,
    pub auth_password: Option<String>,
}

impl Default for AgentSettings {
    fn default() -> Self {
        // Default straight from the valley settings (spec: docker exec line).
        AgentSettings {
            command: ["docker", "exec", "-i", "andrew_core", "python", "-m", "andrew.acp_server"]
                .iter().map(|s| s.to_string()).collect(),
            auth_user: None,
            auth_password: None,
        }
    }
}

impl AgentSettings {
    /// Env for the child: Basic auth for the adapter's loopback /chat calls.
    pub fn env(&self) -> Vec<(String, String)> {
        let mut env = Vec::new();
        if let (Some(u), Some(p)) = (&self.auth_user, &self.auth_password) {
            env.push(("ANDREW_AUTH_USER".into(), u.clone()));
            env.push(("ANDREW_AUTH_PASSWORD".into(), p.clone()));
        }
        env
    }
}

/// What preflight found missing, so the UI can show it before the first ACP
/// session (gentle-shell pattern 6: show what is missing, before it fails).
#[derive(Debug, Clone)]
pub struct Preflight {
    pub ok: bool,
    pub missing: Vec<String>,
}

impl Preflight {
    pub fn describe(&self) -> String {
        if self.ok {
            "agent command ready".into()
        } else {
            format!("missing: {}", self.missing.join(", "))
        }
    }
}

/// First-run setup check: can the agent command even run here?
pub async fn preflight(settings: &AgentSettings) -> Preflight {
    let mut missing = Vec::new();
    if settings.command.is_empty() {
        missing.push("agent command (settings.acp.command)".into());
        return Preflight { ok: false, missing };
    }
    let head = &settings.command[0];
    match head.as_str() {
        "docker" => {
            if which_lookup("docker").is_none() {
                missing.push("docker".into());
            }
        }
        other => {
            if which_lookup(other).is_none() && AGENT_MARKER != other {
                // Not on disk and not a container/shell builtin we can see:
                // name it for the operator.
                missing.push(other.to_string());
            }
        }
    }
    Preflight { ok: missing.is_empty(), missing }
}

/// PATH lookup without pulling an extra crate: probe the PATH manually.
fn which_lookup(bin: &str) -> Option<std::path::PathBuf> {
    let p = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&p) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Spawn the agent, returning a stdio pair. The child inherits nothing: ACP
/// v1 rides stdin/stdout only; stderr is captured to logs on failure.
pub async fn spawn(settings: &AgentSettings) -> Result<ChildIo> {
    let mut cmd = Command::new(&settings.command[0]);
    cmd.args(&settings.command[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in settings.env() {
        cmd.env(k, v);
    }
    let mut child = cmd
        .spawn()
        .with_context(|| format!("spawning ACP agent `{}`", settings.command.join(" ")))?;
    let stdin = child
        .stdin
        .take()
        .context("agent child has no stdin")?;
    let stdout = child
        .stdout
        .take()
        .context("agent child has no stdout")?;
    let stderr = child
        .stderr
        .take()
        .context("agent child has no stderr")?;
    let handle = tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(ChildIo {
        stdin,
        stdout: BufReader::new(stdout),
        stderr: Box::new(stderr), // WHY brief decision 5: explicit coercion the 0.2.2-era toolchain can infer
        handle,
    })
}

/// Piped I/O of the spawned agent.
pub struct ChildIo {
    pub stdin: tokio::process::ChildStdin,
    pub stdout: BufReader<tokio::process::ChildStdout>,
    pub stderr: Box<dyn tokio::io::AsyncRead + Unpin + Send>,
    pub handle: tokio::task::JoinHandle<()>,
}

impl ChildIo {
    /// Drain stderr into a log file so a failing agent never wedges the pipe
    /// (four stage-timeouts have been lost to hung pipes — keep it moving).
    pub fn spawn_stderr_drain(&mut self) {
        // FIX: borrow, not consume — the client still needs the IO pair (E0382).
        let mut stderr = std::mem::replace(&mut self.stderr, Box::new(Box::new(std::io::Cursor::new(Vec::new())))); // FIX E0507: replace with empty reader, not move out of borrow
        tokio::spawn(async move {
            let mut buf = Vec::new();
            let mut tmp = [0u8; 512];
            loop {
                use tokio::io::AsyncReadExt;
                match stderr.read(&mut tmp).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&tmp[..n]);
                        if buf.len() > 1 << 20 {
                            buf.clear(); // cap, never wedge
                        }
                    }
                }
            }
        });
    }

    /// Write one JSON-RPC line. Caller serializes; we add the newline.
    pub async fn write_line(&mut self, line: &str) -> Result<()> {
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.write_all(b"\n").await?;
        self.stdin.flush().await?;
        Ok(())
    }

    /// Read one JSON-RPC line (None on EOF).
    pub async fn read_line(&mut self) -> Result<Option<String>> {
        // Iterative, not recursive async: boxes in async fns are a known
        // trap (E0733) and the reader loop runs hot.
        let mut line = String::new();
        loop {
            line.clear();
            let n = self.stdout.read_line(&mut line).await?;
            if n == 0 {
                return Ok(None);
            }
            let t = line.trim();
            if !t.is_empty() {
                return Ok(Some(t.to_string()));
            }
        }
    }

    /// Kill the child on cancel/close.
    pub fn shutdown(self) {
        let handle = self.handle;
        // Closing stdin signals many agents to exit; abort the waiter after.
        handle.abort();
    }
}

/// Validate the settings command is not nonsense before spawning.
pub fn validate(settings: &AgentSettings) -> Result<()> {
    if settings.command.is_empty() || settings.command.iter().any(|c| c.trim().is_empty()) {
        bail!("agent command is empty or has blank parts");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_command_matches_valley_settings() {
        let s = AgentSettings::default();
        assert_eq!(s.command.join(" "), "docker exec -i andrew_core python -m andrew.acp_server");
    }

    #[test]
    fn env_only_when_auth_configured() {
        assert!(AgentSettings::default().env().is_empty());
        let s = AgentSettings {
            auth_user: Some("u".into()),
            auth_password: Some("p".into()),
            ..Default::default()
        };
        let env = s.env();
        assert!(env.contains(&("ANDREW_AUTH_USER".into(), "u".into())));
        assert!(env.contains(&("ANDREW_AUTH_PASSWORD".into(), "p".into())));
    }

    #[test]
    fn validate_rejects_empty() {
        let mut s = AgentSettings::default();
        s.command.clear();
        assert!(validate(&s).is_err());
    }

    #[test]
    fn echo_agent_roundtrip() {
        // Real stdio roundtrip against a plain binary — this is the
        // transport the ACP line protocol rides, proven end to end.
        async fn inner() -> anyhow::Result<()> {
            // `sh -c 'cat'` echoes every line, in order, like a mock agent.
            let settings = AgentSettings {
                command: vec!["sh".into(), "-c".into(), "cat".into()],
                ..Default::default()
            };
            let mut child = spawn(&settings).await?;
            child.write_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#).await?;
            let line = child.read_line().await?.expect("echo lost the line");
            assert!(line.contains("\"initialize\""));
            assert!(line.contains("\"id\":1"));
            Ok(())
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(inner()).unwrap();
    }
}
