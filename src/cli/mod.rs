use std::process::ExitCode;
use std::process::Stdio;
use std::sync::Arc;

use crate::output::ErrorWriter;
use crate::output::OutputWriter;
use crate::protocol;
use crate::review_session::ReviewPair;
use crate::review_session::ReviewSession;

const USAGE: &str = "usage: review [HEAD [BASE]] [--head HEAD] [--base BASE] [--no-open]";
const HEAD_DEFAULT: &str = "HEAD";
const BASE_PLACEHOLDER_UNTIL_ISSUE_21: &str = "main";

struct Invocation {
    open_browser: bool,
    pair: ReviewPair,
}

enum Parsed {
    Run(Invocation),
    Help,
    Refused(String),
}

pub fn run(
    args: &[String],
    output: &mut dyn OutputWriter,
    errors: &mut dyn ErrorWriter,
) -> ExitCode {
    match parse(args) {
        Parsed::Help => {
            output.write_line(USAGE);
            ExitCode::SUCCESS
        }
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
    let Ok((listener, address)) = protocol::bind() else {
        errors.write_error_line("review could not open a port on 127.0.0.1");
        return ExitCode::FAILURE;
    };
    let session = Arc::new(ReviewSession::start(invocation.pair, &address.to_string()));
    let open_browser = invocation.open_browser;
    let announce = |session: &ReviewSession| {
        output.write_line(&session.announcement());
        output.write_line(&format!("Review open at {}", session.url()));
        if open_browser {
            ask_the_desktop_to_open(&session.url());
        }
    };
    match protocol::serve(listener, session, announce) {
        Ok(()) => ExitCode::SUCCESS,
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
    let mut base: Option<String> = None;
    let mut head: Option<String> = None;
    let mut open_browser = true;
    let mut positional: Vec<String> = Vec::new();
    let mut arguments = args.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--help" | "-h" => return Parsed::Help,
            "--no-open" => open_browser = false,
            "--base" => match arguments.next() {
                Some(value) => base = Some(value.clone()),
                None => return Parsed::Refused("--base needs a value".to_owned()),
            },
            "--head" => match arguments.next() {
                Some(value) => head = Some(value.clone()),
                None => return Parsed::Refused("--head needs a value".to_owned()),
            },
            value if value.starts_with('-') && value.len() > 1 => {
                return Parsed::Refused(format!("review does not understand {value}"));
            }
            value => positional.push(value.to_owned()),
        }
    }
    if positional.len() > 2 {
        return Parsed::Refused("review takes at most two arguments: HEAD then BASE".to_owned());
    }
    if !positional.is_empty() && (head.is_some() || base.is_some()) {
        return Parsed::Refused(
            "review takes either positional refs or --head and --base".to_owned(),
        );
    }
    let mut positional_arguments = positional.into_iter();
    Parsed::Run(Invocation {
        open_browser,
        pair: ReviewPair {
            head: positional_arguments
                .next()
                .or(head)
                .unwrap_or_else(|| HEAD_DEFAULT.to_owned()),
            base: positional_arguments
                .next()
                .or(base)
                .unwrap_or_else(|| BASE_PLACEHOLDER_UNTIL_ISSUE_21.to_owned()),
        },
    })
}
