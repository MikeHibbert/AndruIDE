//! WHY (F5, docs/ui-scan-20261212.md): the Diagnostics card had no memory of
//! the nightly workspace prune. The prune script appends `used before`,
//! `used after`, reclaimed Docker cache and (from now on) the three biggest
//! folders to logs/workspace_prune.log, so the app can report the last run
//! and what it freed instead of guessing from disk free.

use std::path::PathBuf;

/// One folder measured before pruning, in bytes and a short display path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneFolder {
    pub bytes: u64,
    pub path: String,
}

/// The newest entry in `logs/workspace_prune.log`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PruneReport {
    pub timestamp: String,
    pub used_before: Option<u64>,
    pub used_after: Option<u64>,
    pub folders: Vec<PruneFolder>,
    pub reclaimed: Option<u64>,
    pub failure: Option<String>,
}

impl PruneReport {
    /// Space the prune freed according to the two `df -h /` readings.
    pub fn freed(&self) -> Option<u64> {
        Some(self.used_before?.saturating_sub(self.used_after?))
    }

    /// Read the newest parseable prune entry from the usual log locations.
    pub fn load() -> Option<Self> {
        for path in candidates() {
            let Ok(bytes) = std::fs::read(&path) else { continue };
            if let Some(report) = parse_latest(&bytes) {
                return Some(report);
            }
        }
        None
    }
}

/// The prune log lives in the repository's `logs/` folder, which is an
/// ancestor of both the checkout root and `target/debug` when running from
/// the code workspace.
fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(10) {
            out.push(ancestor.join("logs").join("workspace_prune.log"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(10) {
            out.push(ancestor.join("logs").join("workspace_prune.log"));
        }
    }
    out
}

/// Parse the last timestamped entry. The WSL commands can emit UTF-16LE
/// text picked up as raw bytes by PowerShell (each ASCII byte followed by a
/// NUL), so NULs are stripped before splitting into lines.
pub fn parse_latest(bytes: &[u8]) -> Option<PruneReport> {
    let cleaned: Vec<u8> = bytes.iter().copied().filter(|b| *b != 0).collect();
    let text = String::from_utf8_lossy(&cleaned);
    let mut entries: Vec<EntryBuilder> = Vec::new();
    for line in text.lines() {
        if is_timestamp(line) {
            entries.push(EntryBuilder::new(line.trim().to_string()));
        } else if let Some(entry) = entries.last_mut() {
            entry.feed(line);
        }
    }
    entries.pop().map(EntryBuilder::finish)
}

fn is_timestamp(line: &str) -> bool {
    let b = line.as_bytes();
    b.len() >= 19
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit)
        && b[10] == b' '
        && b[11..13].iter().all(u8::is_ascii_digit)
        && b[13] == b':'
        && b[14..16].iter().all(u8::is_ascii_digit)
        && b[16] == b':'
        && b[17..19].iter().all(u8::is_ascii_digit)
}

struct EntryBuilder {
    report: PruneReport,
    in_folders: bool,
}

impl EntryBuilder {
    fn new(timestamp: String) -> Self {
        Self {
            report: PruneReport { timestamp, ..PruneReport::default() },
            in_folders: false,
        }
    }

    fn feed(&mut self, line: &str) {
        if let Some(rest) = line.strip_prefix("    ") {
            if self.in_folders {
                if let Some(folder) = parse_folder(rest) {
                    self.report.folders.push(folder);
                }
            }
            return;
        }
        let Some(rest) = line.strip_prefix("  ") else {
            self.note_failure(line);
            return;
        };
        self.in_folders = false;
        let rest = rest.trim_start();
        if let Some(value) = rest.strip_prefix("used before:") {
            self.report.used_before = parse_size(value);
            self.note_failure(value);
        } else if let Some(value) = rest.strip_prefix("used after:") {
            self.report.used_after = parse_size(value);
            self.note_failure(value);
        } else if let Some(value) = rest.strip_prefix("docker build cache:") {
            self.report.reclaimed = parse_reclaimed(value);
            self.note_failure(value);
        } else if let Some(value) = rest.strip_prefix("target folders older than 7 days:") {
            self.note_failure(value);
        } else if let Some(value) = rest.strip_prefix("scratch older than 3 days:") {
            self.note_failure(value);
        } else if rest.starts_with("biggest folders:") {
            self.in_folders = true;
        } else {
            self.note_failure(rest);
        }
    }

    fn note_failure(&mut self, text: &str) {
        if self.report.failure.is_some() {
            return;
        }
        let lower = text.to_ascii_lowercase();
        if lower.contains("wsl_e_distro_not_found") || lower.contains("there is no distribution with the supplied name") {
            self.report.failure =
                Some("WSL's Ubuntu distribution is missing (WSL_E_DISTRO_NOT_FOUND). The nightly prune could not read the workspace.".into());
        } else if lower.contains("error code:") {
            let reason = text.trim();
            if !reason.is_empty() {
                let mut short: String = reason.chars().take(180).collect();
                if reason.chars().count() > 180 {
                    short.push('…');
                }
                self.report.failure = Some(short);
            }
        }
    }

    fn finish(self) -> PruneReport {
        self.report
    }
}

fn parse_size(text: &str) -> Option<u64> {
    text.split_whitespace().rev().find_map(parse_human_bytes)
}

fn parse_human_bytes(token: &str) -> Option<u64> {
    let token = token.trim().trim_end_matches(',');
    if token.is_empty() {
        return None;
    }
    let idx = token.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(token.len());
    if idx == 0 {
        return None;
    }
    if idx == token.len() {
        return (token == "0").then_some(0);
    }
    let number: f64 = token[..idx].replace(',', ".").parse().ok()?;
    if !number.is_finite() || number < 0. {
        return None;
    }
    let mult = match token[idx..].trim().to_ascii_lowercase().as_str() {
        "b" => 1.0,
        "k" | "kib" => 1024.0,
        "m" | "mib" => 1024.0 * 1024.0,
        "g" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        "kb" => 1000.0,
        "mb" => 1000.0 * 1000.0,
        "gb" => 1000.0 * 1000.0 * 1000.0,
        "tb" => 1000.0 * 1000.0 * 1000.0 * 1000.0,
        _ => return None,
    };
    Some((number * mult).round() as u64)
}

fn parse_reclaimed(text: &str) -> Option<u64> {
    let lower = text.to_ascii_lowercase();
    let marker = "total reclaimed space:";
    let start = lower.find(marker)? + marker.len();
    text.get(start..)?.split_whitespace().next().and_then(parse_human_bytes)
}

fn parse_folder(raw: &str) -> Option<PruneFolder> {
    let raw = raw.trim();
    let idx = raw.find(char::is_whitespace)?;
    let kb: u64 = raw[..idx].parse().ok()?;
    let raw_path = raw[idx..].trim();
    if raw_path.is_empty() {
        return None;
    }
    let path = raw_path
        .split_once("/_data/")
        .map(|(_, rest)| rest)
        .unwrap_or(raw_path)
        .trim_start_matches('/');
    if path.is_empty() {
        return None;
    }
    Some(PruneFolder { bytes: kb.saturating_mul(1024), path: path.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = "2026-12-12 20:31:41\r\n  used before:  Used  136G\r\n  target folders older than 7 days: \r\n  scratch older than 3 days: \r\n  docker build cache: System.Management.Automation.RemoteException Total reclaimed space: 0B\r\n  used after:  Used  136G\r\n";

    #[test]
    fn parses_a_normal_prune_entry() {
        let report = parse_latest(FIRST.as_bytes()).unwrap();
        assert_eq!(report.timestamp, "2026-12-12 20:31:41");
        assert_eq!(report.used_before, Some(136 * 1024 * 1024 * 1024));
        assert_eq!(report.used_after, Some(136 * 1024 * 1024 * 1024));
        assert_eq!(report.freed(), Some(0));
        assert_eq!(report.reclaimed, Some(0));
        assert!(report.folders.is_empty());
        assert!(report.failure.is_none());
    }

    #[test]
    fn last_entry_wins_and_reads_interleaved_utf16_errors() {
        let mut bytes = FIRST.as_bytes().to_vec();
        bytes.extend_from_slice(b"2026-12-16 04:00:01\r\n  used before: ");
        let message = "There is no distribution with the supplied name.  Error code: Wsl/Service/WSL_E_DISTRO_NOT_FOUND If this error was unexpected, please consider searching for existing issues.";
        for unit in message.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes.extend_from_slice(b"\r\n  used after: ");
        for unit in message.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes.extend_from_slice(b"\r\n");
        let report = parse_latest(&bytes).unwrap();
        assert_eq!(report.timestamp, "2026-12-16 04:00:01");
        assert!(report.used_before.is_none());
        assert!(report.used_after.is_none());
        assert!(report.freed().is_none());
        assert!(report.failure.as_deref().unwrap().contains("WSL_E_DISTRO_NOT_FOUND"));
    }

    #[test]
    fn reads_biggest_folders_and_freed_space() {
        let log = "\
2026-12-13 04:00:01
  used before:  Used  150G
  biggest folders:
    106000000 /var/lib/docker/volumes/andrew_workspace_data/_data/code/AndruIDE/target
    4242 /var/lib/docker/volumes/andrew_workspace_data/_data/code
    100 /var/lib/docker/volumes/andrew_workspace_data/_data/code/AndruIDE
  target folders older than 7 days:
  scratch older than 3 days:
  docker build cache: Total reclaimed space: 1.5GB
  used after:  Used  40G
";
        let report = parse_latest(log.as_bytes()).unwrap();
        assert_eq!(report.freed(), Some(110 * 1024 * 1024 * 1024));
        assert_eq!(report.reclaimed, Some(1_500_000_000));
        assert_eq!(report.folders.len(), 3);
        assert_eq!(report.folders[0].bytes, 106_000_000 * 1024);
        assert_eq!(report.folders[0].path, "code/AndruIDE/target");
        assert_eq!(report.folders[2].path, "code/AndruIDE");
    }
}
