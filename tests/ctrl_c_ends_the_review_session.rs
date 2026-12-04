#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;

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
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _startup) = harness::start(&["--no-open"], temporary.path(), None)?;
    assert!(
        review.origin.starts_with("http://127.0.0.1:"),
        "the Review session never opened at {}",
        review.origin
    );

    let before = entries(temporary.path())?;

    review.interrupt()?;
    let status = review.wait()?;
    assert!(status.success(), "exit {:?}", status.code());

    std::thread::sleep(SETTLE);
    let after = entries(temporary.path())?;
    assert_eq!(after, before, "the Review session left something behind");
    Ok(())
}
