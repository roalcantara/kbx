//! Running the five shortcut sources with per-source timeouts and caching snapshots on disk.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::plan::write_json_atomic;
use crate::read::{self, Read};
use crate::shortcut::{Shortcut, Source};

/// Default per-source time limit.
pub const LIMIT: Duration = Duration::from_secs(10);

const CACHE_VERSION: u32 = 1;
const STALE_AFTER: Duration = Duration::from_secs(3600);
const NEOVIM_LUA: &str = include_str!("read/neovim.lua");

/// Paths to the executables and files for the five shortcut sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// Path or command name for `keyclash`.
    pub keyclash: PathBuf,
    /// Path or command name for `ghostty`.
    pub ghostty: PathBuf,
    /// Path or command name for `nvim`.
    pub neovim: PathBuf,
    /// Path to `hotkeys.json`.
    pub hotkeys: PathBuf,
    /// Path to `shortcuts.yaml`.
    pub notes: PathBuf,
}

/// Why scanning one source failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ScanError {
    /// The executable or file does not exist.
    #[error("{0} not found")]
    Missing(String),
    /// The command exceeded its time limit and was stopped.
    #[error("{0} timed out")]
    TimedOut(String),
    /// The command exited with an error or its output could not be parsed.
    #[error("{what}: {why}")]
    Failed {
        /// Which source failed.
        what: String,
        /// Human-readable reason.
        why: String,
    },
}

/// Runs or reads a single `source` using `places`, enforcing `limit` on subprocesses.
///
/// # Errors
///
/// Returns [`ScanError`] if the command/file is missing, times out, fails, or produces invalid output.
pub fn read(source: Source, places: &Places, limit: Duration) -> Result<Read, ScanError> {
    let what = source.label().to_string();
    match source {
        Source::Keyclash => {
            // Keyclash accepts ONLY `--report --json`; any other flag opens its window and never returns.
            let out = run_with_limit(&places.keyclash, &["--report", "--json"], &[], limit, &what)?;
            read::keyclash::read(&out).map_err(|e| ScanError::Failed { what, why: e.0 })
        }
        Source::FnLayer => {
            let text = read_file(&places.hotkeys, &what)?;
            read::hotkeys::read(&text, &places.hotkeys).map_err(|e| ScanError::Failed { what, why: e.0 })
        }
        Source::Ghostty => {
            let out = run_with_limit(&places.ghostty, &["+list-keybinds"], &[], limit, &what)?;
            Ok(read::ghostty::read(&out))
        }
        Source::Neovim => read_neovim(&places.neovim, limit, &what),
        Source::Notes => {
            let text = read_file(&places.notes, &what)?;
            read::notes::read(&text, &places.notes).map_err(|e| ScanError::Failed { what, why: e.0 })
        }
    }
}

fn io_error(err: &io::Error, what: &str) -> ScanError {
    if err.kind() == io::ErrorKind::NotFound {
        ScanError::Missing(what.to_string())
    } else {
        ScanError::Failed {
            what: what.to_string(),
            why: err.to_string(),
        }
    }
}

fn read_file(path: &Path, what: &str) -> Result<String, ScanError> {
    fs::read_to_string(path).map_err(|err| io_error(&err, what))
}

fn read_neovim(nvim: &Path, limit: Duration, what: &str) -> Result<Read, ScanError> {
    let mut script_file = NamedTempFile::new().map_err(|err| ScanError::Failed {
        what: what.to_string(),
        why: err.to_string(),
    })?;
    script_file
        .write_all(NEOVIM_LUA.as_bytes())
        .map_err(|err| ScanError::Failed {
            what: what.to_string(),
            why: err.to_string(),
        })?;
    let out_file = NamedTempFile::new().map_err(|err| ScanError::Failed {
        what: what.to_string(),
        why: err.to_string(),
    })?;

    let lua_cmd = format!("luafile {}", script_file.path().display());
    let out_path = out_file.path().display().to_string();
    let _ = run_with_limit(
        nvim,
        &["--headless", "-c", &lua_cmd, "-c", "qa!"],
        &[("KBX_OUT", out_path.as_str())],
        limit,
        what,
    )?;

    let json = fs::read_to_string(out_file.path()).map_err(|err| ScanError::Failed {
        what: what.to_string(),
        why: err.to_string(),
    })?;
    read::neovim::read(&json).map_err(|e| ScanError::Failed {
        what: what.to_string(),
        why: e.0,
    })
}

fn run_with_limit(
    program: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
    limit: Duration,
    what: &str,
) -> Result<String, ScanError> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    for &(k, v) in envs {
        cmd.env(k, v);
    }

    let mut child = cmd.spawn().map_err(|err| io_error(&err, what))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout = drain(stdout_pipe);
    let stderr = drain(stderr_pipe);

    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ScanError::TimedOut(what.to_string()));
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ScanError::Failed {
                    what: what.to_string(),
                    why: err.to_string(),
                });
            }
        }
    };

    // A process the command left running can hold its pipes open: the limit covers reading them too.
    let left = || deadline.saturating_duration_since(Instant::now());
    let timed_out = |_| ScanError::TimedOut(what.to_string());
    let stdout = stdout.recv_timeout(left()).map_err(timed_out)?;
    let stderr = stderr.recv_timeout(left()).map_err(timed_out)?;

    if !status.success() {
        let err_text = String::from_utf8_lossy(&stderr).trim().to_string();
        let why = if err_text.is_empty() {
            format!("exited with {status}")
        } else {
            err_text
        };
        return Err(ScanError::Failed {
            what: what.to_string(),
            why,
        });
    }

    Ok(String::from_utf8_lossy(&stdout).into_owned())
}

/// Reads `pipe` to its end on a thread of its own.
fn drain<R: io::Read + Send + 'static>(pipe: Option<R>) -> mpsc::Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut reader) = pipe {
            let _ = reader.read_to_end(&mut buf);
        }
        let _ = sender.send(buf);
    });
    receiver
}

#[derive(Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    scanned_at: Option<u64>,
    sources: BTreeMap<Source, Vec<Shortcut>>,
}

/// Cached shortcut lists per source and when they were last scanned.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    /// Timestamp of the last completed scan.
    pub scanned_at: Option<SystemTime>,
    /// Shortcuts keyed by source.
    pub sources: BTreeMap<Source, Vec<Shortcut>>,
}

impl Snapshot {
    /// Loads `cache.json`; returns an empty snapshot when missing, damaged, or from another version.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(file) = serde_json::from_str::<CacheFile>(&text) else {
            return Self::default();
        };
        if file.version != CACHE_VERSION {
            return Self::default();
        }
        Self {
            scanned_at: file.scanned_at.map(|secs| UNIX_EPOCH + Duration::from_secs(secs)),
            sources: file.sources,
        }
    }

    /// Writes `cache.json` atomically via a temporary file in the same folder.
    ///
    /// # Errors
    ///
    /// Returns any filesystem I/O error creating, writing, or renaming the file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let scanned_at = self
            .scanned_at
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let file = CacheFile {
            version: CACHE_VERSION,
            scanned_at,
            sources: self.sources.clone(),
        };
        write_json_atomic(path, &file)
    }

    /// Whether the snapshot has never been scanned or is older than one hour.
    #[must_use]
    pub fn is_stale(&self, now: SystemTime) -> bool {
        let Some(at) = self.scanned_at else {
            return true;
        };
        now.duration_since(at).is_ok_and(|age| age > STALE_AFTER)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant, SystemTime};

    use super::*;
    use crate::shortcut::Source;

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn blank_places(dir: &Path) -> Places {
        Places {
            keyclash: dir.join("no-keyclash"),
            ghostty: dir.join("no-ghostty"),
            neovim: dir.join("no-nvim"),
            hotkeys: dir.join("no-hotkeys.json"),
            notes: dir.join("no-shortcuts.yaml"),
        }
    }

    #[test]
    fn a_missing_command_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let places = blank_places(dir.path());
        assert!(matches!(
            read(Source::Keyclash, &places, LIMIT),
            Err(ScanError::Missing(_))
        ));
        assert!(matches!(
            read(Source::FnLayer, &places, LIMIT),
            Err(ScanError::Missing(_))
        ));
    }

    #[test]
    fn a_hung_command_is_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let mut places = blank_places(dir.path());
        let pid_file = dir.path().join("child.pid");
        places.ghostty = script(
            dir.path(),
            "hang.sh",
            &format!("echo $$ > {}\nexec sleep 30", pid_file.display()),
        );
        let start = Instant::now();
        let err = read(Source::Ghostty, &places, Duration::from_millis(200)).unwrap_err();
        let elapsed = start.elapsed();
        assert!(matches!(err, ScanError::TimedOut(_)), "got: {err:?}");
        assert!(elapsed < Duration::from_secs(2), "took {elapsed:?}");

        if let Ok(pid_str) = fs::read_to_string(&pid_file) {
            let pid = pid_str.trim();
            let alive = std::process::Command::new("kill")
                .args(["-0", pid])
                .status()
                .is_ok_and(|s| s.success());
            assert!(!alive, "child pid {pid} is still alive after timeout");
        }
    }

    #[test]
    fn a_child_left_running_does_not_hold_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let mut places = blank_places(dir.path());
        places.ghostty = script(dir.path(), "daemon.sh", "sleep 5 &\necho 'keybind = super+d=quit'");
        let start = Instant::now();
        let result = read(Source::Ghostty, &places, Duration::from_secs(1));
        let elapsed = start.elapsed();
        assert!(elapsed < Duration::from_secs(3), "took {elapsed:?}");
        assert!(matches!(result, Err(ScanError::TimedOut(_))), "got: {result:?}");
    }

    #[test]
    fn a_failed_command_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let mut places = blank_places(dir.path());
        places.ghostty = script(dir.path(), "fail.sh", "echo 'boom on stderr' >&2\nexit 3");
        let err = read(Source::Ghostty, &places, LIMIT).unwrap_err();
        match err {
            ScanError::Failed { why, .. } => {
                assert!(why.contains("boom on stderr"), "why: {why}");
            }
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    #[test]
    fn large_output_does_not_block() {
        let dir = tempfile::tempdir().unwrap();
        let mut places = blank_places(dir.path());
        places.ghostty = script(
            dir.path(),
            "big.sh",
            "yes '# padding line of sixty characters to exceed two megabytes!' | head -n 35000\necho 'keybind = super+d=new_split:right'",
        );
        let res = read(Source::Ghostty, &places, LIMIT).unwrap();
        assert_eq!(res.shortcuts.len(), 1);
    }

    #[test]
    fn keyclash_gets_only_known_arguments() {
        let dir = tempfile::tempdir().unwrap();
        let mut places = blank_places(dir.path());
        let args_file = dir.path().join("args.txt");
        places.keyclash = script(
            dir.path(),
            "fake-keyclash.sh",
            &format!(
                "echo \"$@\" > {}\necho '{{\"schema_version\":1,\"all_shortcuts\":[]}}'",
                args_file.display()
            ),
        );
        let res = read(Source::Keyclash, &places, LIMIT).unwrap();
        assert_eq!(res.shortcuts.len(), 0);
        assert_eq!(fs::read_to_string(&args_file).unwrap().trim(), "--report --json");
    }

    #[test]
    fn a_damaged_cache_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.json");
        fs::write(&path, "{not json").unwrap();
        let snap = Snapshot::load(&path);
        assert_eq!(snap, Snapshot::default());

        fs::write(&path, r#"{"version":99,"scanned_at":1,"sources":{}}"#).unwrap();
        let snap = Snapshot::load(&path);
        assert_eq!(snap, Snapshot::default());
    }

    #[test]
    fn the_cache_survives() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.json");
        let sc = crate::shortcut::test_shortcut("Ghostty", "New Window", "cmd n");
        let snap = Snapshot {
            scanned_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
            sources: BTreeMap::from([(Source::Ghostty, vec![sc])]),
        };
        snap.save(&path).unwrap();
        assert_eq!(Snapshot::load(&path), snap);

        let entries: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, ["cache.json"]);
    }

    #[test]
    fn is_stale_after_an_hour() {
        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert!(Snapshot::default().is_stale(base));
        let snap = Snapshot {
            scanned_at: Some(base),
            sources: BTreeMap::new(),
        };
        assert!(!snap.is_stale(base + Duration::from_mins(59)));
        assert!(snap.is_stale(base + Duration::from_mins(61)));
    }

    #[test]
    #[ignore = "reads this Mac's real shortcuts"]
    fn reads_this_mac() {
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        let pick = |candidates: &[&str]| -> PathBuf {
            candidates
                .iter()
                .map(PathBuf::from)
                .find(|p| p.is_file())
                .unwrap_or_else(|| PathBuf::from(candidates[0]))
        };
        let places = Places {
            keyclash: pick(&[
                "/opt/homebrew/bin/keyclash",
                "/Applications/Keyclash.app/Contents/MacOS/keyclash",
            ]),
            ghostty: pick(&[
                "/opt/homebrew/bin/ghostty",
                "/Applications/Ghostty.app/Contents/MacOS/ghostty",
            ]),
            neovim: pick(&["/opt/homebrew/bin/nvim", "/usr/local/bin/nvim"]),
            hotkeys: home.join(".config/dots/hotkeys.json"),
            notes: home.join(".config/kodexb/sources/shortcuts.yaml"),
        };
        for source in Source::ALL {
            let res = read(source, &places, LIMIT).unwrap_or_else(|err| panic!("source {source:?} failed: {err}"));
            println!(
                "{:?}: {} shortcuts ({} skipped)",
                source,
                res.shortcuts.len(),
                res.skipped
            );
            assert!(!res.shortcuts.is_empty(), "expected shortcuts from {source:?}");
        }
    }
}
