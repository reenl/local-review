#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;

use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;
use std::time::Instant;

type TestResult = Result<(), Box<dyn Error>>;

const LOCALHOST_PREFIX: &str = "http://127.0.0.1:";
const MARKER_TIMEOUT: Duration = Duration::from_secs(5);

fn path_with_launcher(dir: &Path, script: &str) -> Result<String, Box<dyn Error>> {
    let launcher = dir.join("xdg-open");
    std::fs::write(&launcher, script)?;
    std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755))?;
    let system = std::env::var("PATH").unwrap_or_default();
    Ok(format!("{}:{system}", dir.display()))
}

fn path_with_desktop_launcher(dir: &Path, marker: &Path) -> Result<String, Box<dyn Error>> {
    path_with_launcher(
        dir,
        &format!("#!/bin/sh\necho \"$1\" >> '{}'\n", marker.display()),
    )
}

fn opened_url(marker: &Path) -> Option<String> {
    let deadline = Instant::now() + MARKER_TIMEOUT;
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
    repository::review_repository(temporary.path())?;
    let launcher = temporary.path().join("launcher");
    let marker = temporary.path().join("opened");
    std::fs::create_dir_all(&launcher)?;
    let path = path_with_desktop_launcher(&launcher, &marker)?;

    let (mut review, _) = harness::start(&[], temporary.path(), Some(&path))?;
    let opened = opened_url(&marker).ok_or("no launcher was asked to open anything")?;
    assert_eq!(opened, review.origin);

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn no_open_does_not_ask_the_desktop() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let launcher = temporary.path().join("launcher");
    let marker = temporary.path().join("opened");
    std::fs::create_dir_all(&launcher)?;
    let path = path_with_desktop_launcher(&launcher, &marker)?;

    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), Some(&path))?;
    assert!(review.origin.starts_with(LOCALHOST_PREFIX));
    assert!(!marker.exists(), "review opened a browser anyway");

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn a_launcher_that_refuses_to_run_does_not_fail_the_review() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let launcher = temporary.path().join("launcher");
    std::fs::create_dir_all(&launcher)?;
    let path = path_with_launcher(&launcher, "#!/bin/sh\nexit 1\n")?;

    let (mut review, _) = harness::start(&[], temporary.path(), Some(&path))?;
    assert!(review.origin.starts_with(LOCALHOST_PREFIX));
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn no_browser_or_display_still_announces_and_serves_the_review() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start_with_environment(
        &[],
        temporary.path(),
        Some(""),
        &[("DISPLAY", ""), ("WAYLAND_DISPLAY", "")],
    )?;
    assert!(review.origin.starts_with(LOCALHOST_PREFIX));
    let page = reqwest::blocking::get(format!("{}/", review.origin))?;
    assert_eq!(page.status().as_u16(), 200);
    assert!(page.text()?.contains("./assets/index.js"));
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
