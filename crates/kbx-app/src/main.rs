//! `kbx [--trace]`: resolves the configuration, then runs the panel.

use std::fmt::Display;
use std::process::ExitCode;

use kbx_app::cli;
use kbx_app::config::Config;

fn main() -> ExitCode {
    let options = match cli::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => return fail(error),
    };
    let (Some(home), Some(data)) = (dirs::home_dir(), dirs::data_dir()) else {
        return fail("cannot find the home and data directories");
    };
    // Unreadable preferences do not stop the app: it starts on the defaults and says why in
    // the panel, where someone who launched it from Finder will see it.
    let (config, notices) = match Config::load(&home, &data) {
        Ok(config) => (config, Vec::new()),
        Err(error) => (
            Config::defaults(&home, &data),
            vec![format!("Using the default settings: {error}")],
        ),
    };
    kbx_app::run(config, notices, options.trace);
    ExitCode::SUCCESS
}

/// Reports `error` and fails: without a window, stderr is the only channel.
fn fail(error: impl Display) -> ExitCode {
    #[expect(clippy::print_stderr, reason = "no window exists: stderr is the only channel")]
    {
        eprintln!("kbx: {error}");
    }
    ExitCode::FAILURE
}
