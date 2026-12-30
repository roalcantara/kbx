//! `kbx [--background] [--trace]`: resolves the configuration, then runs the panel, or shows the one already running.

use std::fmt::Display;
use std::process::ExitCode;

use kbx_app::cli;
use kbx_app::config::Config;
use kbx_app::instance::{self, Start};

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
    let instance = match instance::start(config.data_dir(), !options.background) {
        Ok(Start::First(instance)) => Some(instance),
        Ok(Start::Running(Ok(()))) => return ExitCode::SUCCESS,
        Ok(Start::Running(Err(error))) => return fail(format!("kbx runs but does not show its panel: {error}")),
        // Better a second kbx than none.
        Err(error) => {
            report(format!("cannot tell whether kbx already runs: {error}"));
            None
        }
    };
    kbx_app::run(config, notices, options, instance);
    ExitCode::SUCCESS
}

/// Reports `error` and fails.
fn fail(error: impl Display) -> ExitCode {
    report(error);
    ExitCode::FAILURE
}

/// Without a window, stderr is the only channel.
fn report(error: impl Display) {
    #[expect(clippy::print_stderr, reason = "no window exists: stderr is the only channel")]
    {
        eprintln!("kbx: {error}");
    }
}
