use std::process::ExitCode;
use std::process::Stdio;
use std::sync::Arc;

use crate::output::ErrorWriter;
use crate::output::OutputWriter;
use crate::protocol;
use crate::review_session::ReviewPair;
use crate::review_session::ReviewSession;

const USAGE: &str = "usage: review [HEAD [BASE]] [--no-open]";
const HEAD_WHEN_UNNAMED: &str = "HEAD";
const BASE_PLACEHOLDER_UNTIL_ISSUE_21: &str = "main";

struct Invocation {
    open_browser: bool,
    pair: ReviewPair,
}

enum Parsed {
    Run(Invocation),
    Refused(String),
}

pub fn run(
    args: &[String],
    output: &mut dyn OutputWriter,
    errors: &mut dyn ErrorWriter,
) -> ExitCode {
    match parse(args) {
        Parsed::Refused(message) => {
            errors.write_error_line(&message);
            errors.write_error_line(USAGE);
            ExitCode::FAILURE
        }
        Parsed::Run(invocation) => open_review_session(invocation, output, errors),
    }
}

fn open_review_session(
    invocation: Invocation,
    output: &mut dyn OutputWriter,
    errors: &mut dyn ErrorWriter,
) -> ExitCode {
    let Ok(directory) = std::env::current_dir() else {
        errors.write_error_line("review could not find the directory it was run from");
        return ExitCode::FAILURE;
    };
    let Ok((listener, address)) = protocol::bind() else {
        errors.write_error_line("review could not open a port on 127.0.0.1");
        return ExitCode::FAILURE;
    };
    let session = match ReviewSession::start(&directory, invocation.pair, address) {
        Ok(session) => Arc::new(session),
        Err(error) => {
            errors.write_error_line(&error.to_string());
            return ExitCode::FAILURE;
        }
    };
    let open_browser = invocation.open_browser;
    let announce = |session: &ReviewSession| {
        let origin = session.review_origin();
        output.write_line(&session.announcement());
        output.write_line(&format!("Review open at {origin}"));
        if open_browser {
            ask_the_desktop_to_open(&origin);
        }
    };
    match protocol::serve(listener, Arc::clone(&session), announce) {
        Ok(()) => match session.conclusion() {
            Ok(conclusion) => {
                output.write_line(&conclusion.markdown);
                ExitCode::from(conclusion.exit_code)
            }
            Err(error) => {
                errors.write_error_line(&error.to_string());
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            errors.write_error_line(&format!("the Review session ended: {error}"));
            ExitCode::FAILURE
        }
    }
}

fn ask_the_desktop_to_open(url: &str) {
    let opened = std::process::Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    drop(opened);
}

fn parse(args: &[String]) -> Parsed {
    let mut open_browser = true;
    let mut positional: Vec<String> = Vec::new();
    for argument in args {
        match argument.as_str() {
            "--no-open" => open_browser = false,
            value if value.starts_with('-') && value.len() > 1 => {
                return Parsed::Refused(format!("review does not understand {value}"));
            }
            value => positional.push(value.to_owned()),
        }
    }
    if positional.len() > 2 {
        return Parsed::Refused("review takes at most two arguments: HEAD then BASE".to_owned());
    }
    let mut positional_arguments = positional.into_iter();
    Parsed::Run(Invocation {
        open_browser,
        pair: ReviewPair {
            head: positional_arguments
                .next()
                .unwrap_or_else(|| HEAD_WHEN_UNNAMED.to_owned()),
            base: positional_arguments
                .next()
                .unwrap_or_else(|| BASE_PLACEHOLDER_UNTIL_ISSUE_21.to_owned()),
        },
    })
}
