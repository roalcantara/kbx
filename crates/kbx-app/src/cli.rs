//! `kbx [--background] [--trace]`: what the command line asks for.

/// What `kbx` was asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// Start without showing the panel, as at login (`--background`).
    pub background: bool,
    /// Log the show, keystroke and source latencies to stderr (`--trace`).
    pub trace: bool,
}

/// An argument `kbx` does not take.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("usage: kbx [--background] [--trace]; unexpected `{0}`")]
pub struct UsageError(String);

/// Reads the arguments after the program name. `-psn_…`, which macOS once passed to apps opened
/// from Finder, is ignored.
///
/// # Errors
///
/// An unknown argument.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Options, UsageError> {
    let mut options = Options::default();
    for arg in args {
        match arg.as_str() {
            "--background" => options.background = true,
            "--trace" => options.trace = true,
            psn if psn.starts_with("-psn_") => {}
            _ => return Err(UsageError(arg)),
        }
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn runs_the_panel_without_arguments() {
        assert_eq!(parse(args(&[])), Ok(Options::default()));
        assert_eq!(parse(args(&["-psn_0_1"])), Ok(Options::default()));
    }

    #[test]
    fn reads_trace() {
        assert_eq!(
            parse(args(&["--trace"])),
            Ok(Options {
                trace: true,
                ..Options::default()
            })
        );
    }

    #[test]
    fn reads_background() {
        let want = Options {
            background: true,
            ..Options::default()
        };
        assert_eq!(parse(args(&["--background"])), Ok(want));
    }

    #[test]
    fn sync_is_gone() {
        let error = parse(args(&["--sync"])).unwrap_err();
        assert_eq!(
            error.to_string(),
            "usage: kbx [--background] [--trace]; unexpected `--sync`"
        );
    }

    #[test]
    fn rejects_unknown_arguments() {
        assert!(parse(args(&["--sink"])).is_err());
        assert!(parse(args(&["--trace", "--source"])).is_err());
    }
}
