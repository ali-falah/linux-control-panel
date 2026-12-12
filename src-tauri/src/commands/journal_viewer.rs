use tauri::{AppHandle, Emitter};
use serde::Serialize;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};

static LIVE_STREAM_ACTIVE: AtomicBool = AtomicBool::new(false);
static LIVE_STREAM_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Default number of entries returned for an explicit time range.
/// Old behaviour was a hard 150 (no range) / 2000 (with range) — far too small
/// to inspect a busy week.
const DEFAULT_MAX_ENTRIES: usize = 20_000;
/// Hard ceiling so a single request can never exhaust memory.
const ABSOLUTE_MAX_ENTRIES: usize = 200_000;

/// A journal entry with only the fields the UI renders.
///
/// The field names match journald's own so the frontend keeps working
/// unchanged, but the payload is ~4x smaller than the raw journalctl JSON
/// (which also carries __CURSOR, __MONOTONIC_TIMESTAMP, _BOOT_ID, …).
#[derive(Debug, Clone, Serialize)]
pub struct JournalEntry {
    #[serde(rename = "__CURSOR")]
    pub cursor: String,
    #[serde(rename = "__REALTIME_TIMESTAMP")]
    pub ts: String,
    #[serde(rename = "PRIORITY")]
    pub prio: u8,
    #[serde(rename = "MESSAGE")]
    pub message: String,
    #[serde(rename = "_SYSTEMD_UNIT", skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(rename = "SYSLOG_IDENTIFIER", skip_serializing_if = "String::is_empty")]
    pub ident: String,
    #[serde(rename = "_PID", skip_serializing_if = "String::is_empty")]
    pub pid: String,
    #[serde(rename = "_COMM", skip_serializing_if = "String::is_empty")]
    pub comm: String,
    #[serde(rename = "_EXE", skip_serializing_if = "String::is_empty")]
    pub exe: String,
    #[serde(rename = "_CMDLINE", skip_serializing_if = "String::is_empty")]
    pub cmdline: String,
    #[serde(rename = "_SYSTEMD_CGROUP", skip_serializing_if = "String::is_empty")]
    pub cgroup: String,
    #[serde(rename = "_TRANSPORT", skip_serializing_if = "String::is_empty")]
    pub transport: String,
    #[serde(rename = "_UID", skip_serializing_if = "String::is_empty")]
    pub uid: String,
    #[serde(rename = "_GID", skip_serializing_if = "String::is_empty")]
    pub gid: String,
    #[serde(rename = "_HOSTNAME", skip_serializing_if = "String::is_empty")]
    pub hostname: String,
    #[serde(rename = "_BOOT_ID", skip_serializing_if = "String::is_empty")]
    pub boot_id: String,
    #[serde(rename = "_MACHINE_ID", skip_serializing_if = "String::is_empty")]
    pub machine_id: String,
}

/// One page of journal entries plus the metadata the UI needs to page on.
#[derive(Debug, Serialize)]
pub struct JournalPage {
    /// newest first
    pub entries: Vec<JournalEntry>,
    /// number of entries in this page
    pub returned: usize,
    /// true when the range holds more entries than this page
    pub truncated: bool,
    /// timestamp (µs) of the oldest entry in this page — used to fetch older entries
    pub oldest_ts: Option<String>,
    /// journal cursor of the oldest entry — used for true cursor paging
    pub oldest_cursor: Option<String>,
    /// wall-clock time the fetch took
    pub elapsed_ms: u64,
}

/// Parse one `journalctl -o json` line into a compact entry.
fn parse_journal_line(line: &str) -> Option<JournalEntry> {
    let value: Value = serde_json::from_str(line).ok()?;
    let cursor = value
        .get("__CURSOR")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let text = |key: &str| -> String {
        value
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };

    // MESSAGE may be a string or an array of lines
    let message = match value.get("MESSAGE") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| v.as_str().unwrap_or_default().to_string())
            .collect::<Vec<_>>()
            .join("\n"),
        Some(other) => other.to_string(),
        None => String::new(),
    };

    Some(JournalEntry {
        cursor,
        ts: text("__REALTIME_TIMESTAMP"),
        // journald emits PRIORITY as a string ("6"), not a number
        prio: value
            .get("PRIORITY")
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
            })
            .unwrap_or(6) as u8,
        message,
        unit: text("_SYSTEMD_UNIT"),
        ident: text("SYSLOG_IDENTIFIER"),
        pid: text("_PID"),
        comm: text("_COMM"),
        exe: text("_EXE"),
        cmdline: text("_CMDLINE"),
        cgroup: text("_SYSTEMD_CGROUP"),
        transport: text("_TRANSPORT"),
        uid: text("_UID"),
        gid: text("_GID"),
        hostname: text("_HOSTNAME"),
        boot_id: text("_BOOT_ID"),
        machine_id: text("_MACHINE_ID"),
    })
}

#[tauri::command]
pub async fn get_journal_logs(
    unit_filter: Option<String>,
    priority: Option<u8>,
    since_filter: Option<String>,
    until_filter: Option<String>,
    max_entries: Option<usize>,
    user_mode: Option<bool>,
    boot: Option<bool>,
    cursor: Option<String>,
) -> Result<JournalPage, String> {
    let started = std::time::Instant::now();
    let limit = max_entries
        .unwrap_or(DEFAULT_MAX_ENTRIES)
        .clamp(100, ABSOLUTE_MAX_ENTRIES);

    let mut cmd = crate::utils::privilege::tokio::Command::new("journalctl");

    if user_mode.unwrap_or(false) {
        cmd.arg("--user");
    }
    if boot.unwrap_or(false) {
        cmd.arg("-b");
    }

    let cursor_filter = cursor.filter(|c| !c.trim().is_empty());
    if let Some(ref cursor) = cursor_filter {
        cmd.arg("--cursor").arg(cursor);
        cmd.arg("--reverse");
    }

    // Ask for one extra entry so we can tell the user the range was truncated
    cmd.arg("-n").arg((limit + 1).to_string());
    cmd.arg("-o").arg("json"); // JSON output
    cmd.arg("--no-pager");

    if let Some(unit) = unit_filter {
        let clean = unit.trim();
        if !clean.is_empty() {
            cmd.arg("-u").arg(clean);
        }
    }

    if let Some(prio) = priority {
        cmd.arg("-p").arg(prio.to_string());
    }

    if let Some(since) = since_filter {
        let clean = since.trim();
        if !clean.is_empty() {
            cmd.arg("--since").arg(clean);
        }
    }

    if let Some(until) = until_filter {
        let clean = until.trim();
        if !clean.is_empty() {
            cmd.arg("--until").arg(clean);
        }
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::null());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to run journalctl: {e}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "journalctl produced no stdout".to_string())?;

    // Stream the output instead of buffering the whole thing in one String
    let mut reader = BufReader::new(stdout).lines();

    let read = ::tokio::time::timeout(std::time::Duration::from_secs(30), async {
        let mut entries: Vec<JournalEntry> = Vec::with_capacity(limit.min(4096));
        let mut truncated = false;

        while let Some(line) = reader
            .next_line()
            .await
            .map_err(|e| format!("Failed to read journalctl output: {e}"))?
        {
            if line.trim().is_empty() {
                continue;
            }
            if let Some(entry) = parse_journal_line(&line) {
                if let Some(ref cursor) = cursor_filter {
                    if entry.cursor == *cursor {
                        continue;
                    }
                }
                entries.push(entry);
                if entries.len() > limit {
                    truncated = true;
                    break;
                }
            }
        }

        Ok::<_, String>((entries, truncated))
    })
    .await;

    let _ = child.kill().await;

    let (mut entries, truncated) = read.map_err(|_| {
        "Fetching journal logs took too long; narrow the range and try again.".to_string()
    })??;

    // Without a cursor journalctl emits oldest first; with --reverse it is
    // already newest first. Both paths want newest first.
    if cursor_filter.is_none() {
        entries.reverse();
    }
    // The extra record used to detect truncation is the oldest one.
    if truncated && entries.len() > limit {
        entries.pop();
    }

    let oldest_ts = entries.last().map(|e| e.ts.clone());
    let oldest_cursor = entries.last().map(|e| e.cursor.clone());
    let returned = entries.len();

    Ok(JournalPage {
        entries,
        returned,
        truncated,
        oldest_ts,
        oldest_cursor,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// Count every entry in the selected range without transferring them.
///
/// Runs separately from the page fetch (and in parallel with it) so the UI
/// can show "2,501 of 87,203 entries" without blocking the table. The `-o cat`
/// output is used because it is far lighter than the full JSON.
#[tauri::command]
pub async fn count_journal_entries(
    unit_filter: Option<String>,
    priority: Option<u8>,
    since_filter: Option<String>,
    until_filter: Option<String>,
    user_mode: Option<bool>,
    boot: Option<bool>,
) -> Result<u64, String> {
    let mut cmd = crate::utils::privilege::tokio::Command::new("journalctl");
    if user_mode.unwrap_or(false) {
        cmd.arg("--user");
    }
    if boot.unwrap_or(false) {
        cmd.arg("-b");
    }
    // JSON is one line per entry, so multi-line messages are counted once.
    cmd.arg("-o").arg("json");
    cmd.arg("--output-fields=MESSAGE");
    cmd.arg("--no-pager");

    if let Some(unit) = unit_filter {
        let clean = unit.trim();
        if !clean.is_empty() {
            cmd.arg("-u").arg(clean);
        }
    }

    if let Some(prio) = priority {
        cmd.arg("-p").arg(prio.to_string());
    }

    if let Some(since) = since_filter {
        let clean = since.trim();
        if !clean.is_empty() {
            cmd.arg("--since").arg(clean);
        }
    }

    if let Some(until) = until_filter {
        let clean = until.trim();
        if !clean.is_empty() {
            cmd.arg("--until").arg(clean);
        }
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::null());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to run journalctl: {e}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "journalctl produced no stdout".to_string())?;

    let mut reader = BufReader::new(stdout).lines();

    let counted = tokio::time::timeout(tokio::time::Duration::from_secs(30), async {
        let mut count: u64 = 0;
        while let Some(line) = reader
            .next_line()
            .await
            .map_err(|e| format!("Failed to read journalctl output: {e}"))?
        {
            if !line.trim().is_empty() {
                count += 1;
            }
        }
        Ok::<u64, String>(count)
    })
    .await;

    let _ = child.kill().await;

    match counted {
        Ok(Ok(count)) => Ok(count),
        Ok(Err(e)) => Err(e),
        Err(_) => Err("Counting the selected range took too long; narrow the range.".to_string()),
    }
}

#[tauri::command]
pub async fn start_journal_live_stream(
    app: AppHandle,
    unit_filter: Option<String>,
    priority: Option<u8>,
    user_mode: Option<bool>,
    boot: Option<bool>,
) -> Result<(), String> {
    let generation = LIVE_STREAM_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    LIVE_STREAM_ACTIVE.store(true, Ordering::SeqCst);

    let mut cmd = tokio::process::Command::new("journalctl");
    if user_mode.unwrap_or(false) {
        cmd.arg("--user");
    }
    if boot.unwrap_or(false) {
        cmd.arg("-b");
    }
    cmd.args(["-f", "-n", "0", "-o", "json", "--no-pager"]);
    cmd.kill_on_drop(true);

    if let Some(unit) = unit_filter {
        let clean = unit.trim().to_string();
        if !clean.is_empty() {
            cmd.args(["-u", &clean]);
        }
    }

    if let Some(prio) = priority {
        cmd.args(["-p", &prio.to_string()]);
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::null());

    let mut child = cmd.spawn().map_err(|e| {
        LIVE_STREAM_ACTIVE.store(false, Ordering::SeqCst);
        format!("Failed to start journalctl -f: {e}")
    })?;

    let stdout = child.stdout.take().ok_or_else(|| {
        LIVE_STREAM_ACTIVE.store(false, Ordering::SeqCst);
        "journalctl -f produced no stdout".to_string()
    })?;

    tokio::spawn(async move {
        let mut reader = BufReader::new(stdout).lines();

        while LIVE_STREAM_ACTIVE.load(Ordering::SeqCst)
            && LIVE_STREAM_GENERATION.load(Ordering::SeqCst) == generation
        {
            tokio::select! {
                line_res = reader.next_line() => {
                    match line_res {
                        Ok(Some(line)) => {
                            if !line.trim().is_empty() {
                                if let Some(entry) = parse_journal_line(&line) {
                                    let _ = app.emit("journal-live-log", entry);
                                }
                            }
                        }
                        _ => break,
                    }
                }
                _ = tokio::time::sleep(tokio::time::Duration::from_millis(50)) => {}
            }
        }

        let _ = child.kill().await;
        if LIVE_STREAM_GENERATION.load(Ordering::SeqCst) == generation {
            LIVE_STREAM_ACTIVE.store(false, Ordering::SeqCst);
        }
    });

    Ok(())
}

#[tauri::command]
pub fn stop_journal_live_stream() {
    LIVE_STREAM_GENERATION.fetch_add(1, Ordering::SeqCst);
    LIVE_STREAM_ACTIVE.store(false, Ordering::SeqCst);
}

/// The export filename comes from the webview, so it may only ever be a single
/// path component: `Path::join` honours `../` and replaces the base outright
/// for an absolute name, either of which would write anywhere the user can.
fn ensure_export_filename(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("The export file name is empty.".to_string());
    }
    if name == "." || name == ".." {
        return Err(format!("Refused to write an export to '{name}'."));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(format!("The export file name must not contain a path: {name}"));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!("The export file name contains unsupported characters: {name}"));
    }
    Ok(())
}

#[tauri::command]
pub async fn export_journal_logs_to_file(filename: String, content: String) -> Result<String, String> {
    let name = filename.trim();
    ensure_export_filename(name)?;

    let download_dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));

    let target_path = download_dir.join(name);
    tokio::fs::write(&target_path, content.as_bytes())
        .await
        .map_err(|e| format!("Failed to write export file: {e}"))?;

    Ok(target_path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::ensure_export_filename;

    #[test]
    fn export_filenames_are_single_components() {
        for name in [
            "journal-logs-2026-11-11T10-22-33-123Z.csv",
            "auth-full-2026-11-11.csv",
            "audit.txt",
            "a_b-c1.csv",
        ] {
            ensure_export_filename(name).expect(name);
        }
    }

    /// The command itself: it must actually write the file and return the path
    /// it wrote to, or the export silently produces nothing.
    #[test]
    fn export_writes_the_file_and_returns_its_path() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let name = format!("lcp-selftest-{}.csv", std::process::id());
        let content = "a,b\n1,2";
        let path = rt
            .block_on(super::export_journal_logs_to_file(name.clone(), content.to_string()))
            .expect("export must succeed");
        let written = std::fs::read_to_string(&path).expect("file must exist and be readable");
        assert_eq!(written, content, "the written bytes must match");
        assert!(
            std::path::Path::new(&path).ends_with(&name),
            "the file must be named as requested: {path}"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn export_rejects_a_traversal_filename_without_writing() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let err = rt
            .block_on(super::export_journal_logs_to_file(
                "../lcp-evil.csv".to_string(),
                "x".to_string(),
            ))
            .expect_err("traversal must be refused");
        assert!(err.contains("path"), "the error must name the problem: {err}");
    }

    #[test]
    fn export_filenames_cannot_escape_the_download_directory() {
        for name in [
            "",
            ".",
            "..",
            "../.bashrc",
            "../../etc/cron.d/pwn",
            "/etc/cron.d/pwn",
            "sub/dir.csv",
            "name with space.csv",
            "name\n.csv",
            "na\u{0000}me.csv",
        ] {
            assert!(
                ensure_export_filename(name).is_err(),
                "{name:?} must be refused"
            );
        }
    }
}

