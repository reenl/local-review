mod common;

use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn review_prints_a_stable_url_line_on_stdout() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let mut review = common::start(&["--no-open"], temporary.path())?;

    let announcement = review
        .startup
        .first()
        .ok_or("review printed nothing before its URL")?;
    assert!(
        announcement.starts_with("Reviewing ") && announcement.contains("..."),
        "review printed {announcement}"
    );
    assert_eq!(
        review.startup.len(),
        1,
        "review printed {:?}",
        review.startup
    );
    let port: u16 = review
        .origin
        .strip_prefix("http://127.0.0.1:")
        .ok_or(format!("review opened at {}", review.origin))?
        .parse()?;
    assert!(port > 0, "review offered port {port}");

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}

#[test]
fn two_review_sessions_do_not_share_a_port() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let first = common::start(&["--no-open"], temporary.path())?;
    let second = common::start(&["--no-open"], temporary.path())?;
    assert_ne!(first.origin, second.origin);
    Ok(())
}
