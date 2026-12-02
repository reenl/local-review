mod common;

use std::error::Error;
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn ctrl_c_ends_the_review_session_and_writes_nothing() -> TestResult {
    let repository = tempfile::tempdir()?;
    let mut review = common::start(&["--no-open"], repository.path())?;
    let before: Vec<String> = std::fs::read_dir(repository.path())?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<String>, std::io::Error>>()?;
    assert!(before.is_empty(), "the Review session created {before:?}");

    review.interrupt()?;
    let status = review.wait()?;
    assert!(status.success(), "exit {:?}", status.code());

    let extra = review.next_line(Duration::from_secs(2));
    assert!(extra.is_none(), "review printed {extra:?} on the way out");

    let after: Vec<String> = std::fs::read_dir(repository.path())?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<String>, std::io::Error>>()?;
    assert!(after.is_empty(), "the Review session left {after:?}");
    Ok(())
}
