//! One kbx at a time: the first holds a lock in the data folder, and a later start asks it to show its panel.

use std::fs::{self, File, TryLockError};
use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

/// How often a later start tries to reach a first one that is still opening its socket, and the wait between tries.
const TRIES: u32 = 20;
const WAIT: Duration = Duration::from_millis(50);

/// What starting kbx found.
#[derive(Debug)]
pub enum Start {
    /// No other kbx runs: this one is it, for as long as the [`Instance`] lives.
    First(Instance),
    /// Another kbx runs; the error says why it could not be asked to show its panel.
    Running(io::Result<()>),
}

/// The running kbx: its lock, and the socket later starts connect to.
#[derive(Debug)]
pub struct Instance {
    lock: File,
    listener: UnixListener,
}

/// Claims `dir` for this process. When another kbx has it, that one is asked to show its panel if `show`.
///
/// The system releases the lock however the process ends, so a crash leaves nothing to clean up.
///
/// # Errors
///
/// `dir` cannot hold the lock or the socket, so nobody can tell whether a kbx runs.
pub fn start(dir: &Path, show: bool) -> io::Result<Start> {
    fs::create_dir_all(dir)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("kbx.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            let asked = if show { ask_to_show(&socket(dir)) } else { Ok(()) };
            return Ok(Start::Running(asked));
        }
        Err(TryLockError::Error(error)) => return Err(error),
    }
    let socket = socket(dir);
    match fs::remove_file(&socket) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let listener = UnixListener::bind(socket)?;
    Ok(Start::First(Instance { lock, listener }))
}

impl Instance {
    /// Calls `on_show` each time a later start asks for the panel, for the process's lifetime.
    pub fn listen(self, on_show: impl Fn() + Send + 'static) {
        thread::spawn(move || {
            let _lock = self.lock;
            for _ in self.listener.incoming().flatten() {
                on_show();
            }
        });
    }
}

fn socket(dir: &Path) -> PathBuf {
    dir.join("kbx.sock")
}

/// Connecting is the whole message.
fn ask_to_show(socket: &Path) -> io::Result<()> {
    let mut tries = 1;
    loop {
        match UnixStream::connect(socket) {
            Ok(_) => return Ok(()),
            Err(error) if tries == TRIES => return Err(error),
            Err(_) => {
                tries += 1;
                thread::sleep(WAIT);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    const SOON: Duration = Duration::from_secs(2);

    fn first(dir: &Path) -> Instance {
        match start(dir, true).unwrap() {
            Start::First(instance) => instance,
            Start::Running(_) => panic!("no other kbx runs"),
        }
    }

    /// A running kbx, and the requests it gets.
    fn listening() -> (tempfile::TempDir, mpsc::Receiver<()>) {
        let dir = tempfile::tempdir().unwrap();
        let (sender, shows) = mpsc::channel();
        first(dir.path()).listen(move || sender.send(()).unwrap());
        (dir, shows)
    }

    #[test]
    fn a_second_start_shows_the_first() {
        let (dir, shows) = listening();
        for _ in 0..2 {
            assert!(matches!(start(dir.path(), true).unwrap(), Start::Running(Ok(()))));
            shows.recv_timeout(SOON).unwrap();
        }
    }

    #[test]
    fn a_second_start_in_the_background_shows_nothing() {
        let (dir, shows) = listening();
        assert!(matches!(start(dir.path(), false).unwrap(), Start::Running(Ok(()))));
        assert!(shows.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn a_running_kbx_that_does_not_answer_still_runs() {
        let dir = tempfile::tempdir().unwrap();
        let _first = first(dir.path());
        fs::remove_file(dir.path().join("kbx.sock")).unwrap();
        assert!(matches!(start(dir.path(), true).unwrap(), Start::Running(Err(_))));
    }

    #[test]
    fn a_kbx_that_ended_leaves_its_place() {
        let dir = tempfile::tempdir().unwrap();
        drop(first(dir.path()));
        assert!(dir.path().join("kbx.sock").exists(), "a crash leaves the socket");
        let _again = first(dir.path());
    }
}
