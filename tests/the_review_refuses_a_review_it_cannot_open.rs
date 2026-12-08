#[path = "common/repository.rs"]
mod repository;

use std::error::Error;
use std::io::BufRead;
use std::io::BufReader;
use std::path::Path;
use std::process::Command;
use std::process::ExitStatus;
use std::process::Stdio;
use std::sync::mpsc::channel;
use std::thread::spawn;
use std::time::Duration;
use std::time::Instant;

type TestResult = Result<(), Box<dyn Error>>;

const NO_SUCH_REF: &str = "feature-that-was-never-written";
const END_TIMEOUT: Duration = Duration::from_secs(15);
const SPIN: Duration = Duration::from_millis(20);
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);

struct Ending {
    stdout: Vec<String>,
    stderr: Vec<String>,
    status: ExitStatus,
}

fn run_until_it_ends(args: &[&str], cwd: &Path) -> Result<Ending, Box<dyn Error>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_review"))
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or("review produced no stdout to read")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("review produced no stderr to read")?;
    let (stdout_tx, stdout_rx) = channel();
    let (stderr_tx, stderr_rx) = channel();
    spawn(move || {
        let lines: Vec<String> = BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .collect();
        let _ = stdout_tx.send(lines);
    });
    spawn(move || {
        let lines: Vec<String> = BufReader::new(stderr)
            .lines()
            .map_while(Result::ok)
            .collect();
        let _ = stderr_tx.send(lines);
    });
    let deadline = Instant::now() + END_TIMEOUT;
    let status = loop {
        match child.try_wait()? {
            Some(status) => break status,
            None if Instant::now() < deadline => std::thread::sleep(SPIN),
            None => {
                return Err("review kept a Review session open instead of refusing"
                    .to_owned()
                    .into());
            }
        }
    };
    Ok(Ending {
        stdout: stdout_rx.recv_timeout(DRAIN_TIMEOUT).unwrap_or_default(),
        stderr: stderr_rx.recv_timeout(DRAIN_TIMEOUT).unwrap_or_default(),
        status,
    })
}

#[test]
fn the_review_refuses_a_ref_it_cannot_name() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;

    let pair = [NO_SUCH_REF, repository::MAIN, "--no-open"];
    let ending = run_until_it_ends(&pair, temporary.path())?;

    assert!(!ending.status.success(), "exit {:?}", ending.status.code());
    assert!(
        ending.stdout.is_empty(),
        "review announced a session it never computed: {:?}",
        ending.stdout
    );
    assert_eq!(
        ending.stderr.first().map(String::as_str),
        Some(format!("review found no {NO_SUCH_REF} in this repository").as_str())
    );
    Ok(())
}

#[test]
fn the_review_refuses_a_directory_that_is_not_a_repository() -> TestResult {
    let temporary = tempfile::tempdir()?;

    let ending = run_until_it_ends(&["--no-open"], temporary.path())?;

    assert!(!ending.status.success(), "exit {:?}", ending.status.code());
    assert!(
        ending.stdout.is_empty(),
        "review announced a session it never computed: {:?}",
        ending.stdout
    );
    assert_eq!(
        ending.stderr.first().map(String::as_str),
        Some(
            format!(
                "review found no git repository in {}",
                temporary.path().display()
            )
            .as_str()
        )
    );
    Ok(())
}

#[test]
fn a_repository_without_commits_gets_a_plain_message() -> TestResult {
    let temporary = tempfile::tempdir()?;
    git2::Repository::init(temporary.path())?;
    let ending = run_until_it_ends(&["--no-open"], temporary.path())?;
    assert!(!ending.status.success());
    assert_eq!(ending.stdout, Vec::<String>::new());
    assert_eq!(
        ending.stderr.first().map(String::as_str),
        Some("review found no commits in this repository; create a commit before reviewing")
    );
    Ok(())
}

#[test]
fn an_unresolved_base_asks_for_an_explicit_base() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    repo.config()?
        .set_str("init.defaultBranch", "missing-default")?;
    repo.find_branch("main", git2::BranchType::Local)?
        .delete()?;
    let ending = run_until_it_ends(&["--no-open"], temporary.path())?;
    assert!(!ending.status.success());
    assert_eq!(ending.stdout, Vec::<String>::new());
    assert_eq!(
        ending.stderr.first().map(String::as_str),
        Some("review could not resolve Base; name it with review HEAD BASE or --base BASE")
    );
    Ok(())
}

#[test]
fn missing_or_conflicting_named_refs_are_refused_before_starting_a_session() -> TestResult {
    let temporary = tempfile::tempdir()?;
    for (args, message) in [
        (vec!["--head"], "review needs a ref or commit after --head"),
        (
            vec!["--base", "--no-open"],
            "review needs a ref or commit after --base",
        ),
        (
            vec!["--head", "feature", "--head", "other"],
            "review received --head more than once",
        ),
        (
            vec!["feature", "--head", "other"],
            "review received Head both positionally and through --head",
        ),
        (
            vec!["feature", "main", "--base", "other"],
            "review received Base both positionally and through --base",
        ),
    ] {
        let ending = run_until_it_ends(&args, temporary.path())?;
        assert!(!ending.status.success());
        assert_eq!(ending.stdout, Vec::<String>::new());
        assert_eq!(ending.stderr.first().map(String::as_str), Some(message));
    }
    Ok(())
}
