#[path = "common/review.rs"]
mod harness;

use std::error::Error;
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

const SETTLE: Duration = Duration::from_millis(200);

fn entries(dir: &std::path::Path) -> Result<Vec<String>, Box<dyn Error>> {
    std::fs::read_dir(dir)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect()
}

#[test]
fn ctrl_c_ends_the_review_session_and_writes_nothing() -> TestResult {
    let repository = tempfile::tempdir()?;
    let (mut review, _startup) = harness::start(&["--no-open"], repository.path(), None)?;
    assert!(
        review.origin.starts_with("http://127.0.0.1:"),
        "the Review session never opened at {}",
        review.origin
    );

    let before = entries(repository.path())?;
    assert!(before.is_empty(), "the Review session created {before:?}");

    review.interrupt()?;
    let status = review.wait()?;
    assert!(status.success(), "exit {:?}", status.code());

    std::thread::sleep(SETTLE);
    let after = entries(repository.path())?;
    assert!(after.is_empty(), "the Review session left {after:?}");
    Ok(())
}
