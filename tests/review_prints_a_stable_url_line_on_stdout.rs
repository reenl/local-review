#[path = "common/review.rs"]
mod harness;

use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const LOCALHOST_PREFIX: &str = "http://127.0.0.1:";

fn port_of(origin: &str) -> Result<u16, Box<dyn Error>> {
    Ok(origin
        .strip_prefix(LOCALHOST_PREFIX)
        .ok_or(format!("review opened at {origin}"))?
        .parse()?)
}

#[test]
fn review_prints_a_stable_url_line_on_stdout() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let (mut review, startup) = harness::start(&["--no-open"], temporary.path(), None)?;

    assert_eq!(
        startup.len(),
        1,
        "review printed {startup:?} before its URL"
    );
    let announcement = startup
        .first()
        .ok_or("review printed nothing before its URL")?;
    assert!(
        announcement.starts_with("Reviewing ") && announcement.contains("..."),
        "review printed {announcement}"
    );
    let port = port_of(&review.origin)?;
    assert!(port > 0, "review offered port {port}");

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}

#[test]
fn review_names_the_pair_it_was_given() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let (mut review, startup) = harness::start(&["v2", "v1", "--no-open"], temporary.path(), None)?;

    assert_eq!(
        startup.first().map(String::as_str),
        Some("Reviewing v1...v2"),
        "review named {} for the pair v1 and v2",
        startup.join(" ")
    );
    assert!(review.origin.starts_with(LOCALHOST_PREFIX));

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}

#[test]
fn two_review_sessions_do_not_share_a_port() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let (first, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let (second, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    assert_ne!(first.origin, second.origin);
    Ok(())
}
