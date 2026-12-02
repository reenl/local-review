mod common;

use std::error::Error;
use std::path::Path;
use std::time::Duration;
use std::time::Instant;

type TestResult = Result<(), Box<dyn Error>>;

fn opened_url(marker: &Path) -> Option<String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(text) = std::fs::read_to_string(marker)
            && !text.is_empty()
        {
            return Some(text.trim().to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

#[test]
fn review_asks_the_desktop_to_open_its_own_url() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let launcher = temporary.path().join("launcher");
    let marker = temporary.path().join("opened");
    std::fs::create_dir_all(&launcher)?;
    let path = common::path_with_fake_xdg_open(&launcher, &marker)?;

    let mut review = common::start_with_path(&[], temporary.path(), Some(&path))?;
    let opened = opened_url(&marker).ok_or("no launcher was asked to open anything")?;
    assert_eq!(opened, review.origin);

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}

#[test]
fn no_open_does_not_ask_the_desktop() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let launcher = temporary.path().join("launcher");
    let marker = temporary.path().join("opened");
    std::fs::create_dir_all(&launcher)?;
    let path = common::path_with_fake_xdg_open(&launcher, &marker)?;

    let mut review = common::start_with_path(&["--no-open"], temporary.path(), Some(&path))?;
    assert!(review.origin.starts_with("http://127.0.0.1:"));
    assert!(!marker.exists(), "review opened a browser anyway");

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}

#[test]
fn a_launcher_that_refuses_to_run_does_not_fail_the_review() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let launcher = temporary.path().join("launcher");
    std::fs::create_dir_all(&launcher)?;
    let path = common::path_with_launcher(&launcher, "#!/bin/sh\nexit 1\n")?;

    let mut review = common::start_with_path(&[], temporary.path(), Some(&path))?;
    assert!(review.origin.starts_with("http://127.0.0.1:"));
    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}
