#[path = "common/diff_version.rs"]
mod diff_version;
#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/response.rs"]
mod response;

use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const OTHERS_PATH: &str = "notes/merged_by_someone_else.md";
const OTHERS_TEXT: &str = "work merged into Base while the reviewer was away\n";
const STALE: &str = "stale";

fn paths_of(version: &review::DiffVersion) -> Vec<String> {
    version.files.iter().map(|file| file.path.clone()).collect()
}

#[test]
fn what_was_merged_into_base_is_not_the_reviewers_change() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    repository::switch(&repository, repository::MAIN)?;
    repository::write_file(temporary.path(), OTHERS_PATH, OTHERS_TEXT)?;
    let base_oid = repository::commit(
        &repository,
        repository::MAIN,
        "someone else merged into main",
    )?;

    let pair = [repository::FEATURE, repository::MAIN, "--no-open"];
    let (mut review, _) = harness::start(&pair, temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;

    assert_eq!(paths_of(&version), vec![repository::PLAN_PATH.to_owned()]);
    assert_eq!(version.base_oid, base_oid.to_string());
    assert_ne!(
        version.merge_base_oid, version.base_oid,
        "the Diff version was measured from the Base tip, not from the merge base"
    );

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn a_head_behind_base_still_reviews() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let base_oid = repository::tip(&repository, repository::MAIN)?;
    let stale_oid = repository::branch_at(&repository, STALE, base_oid)?;

    let pair = [STALE, repository::MAIN, "--no-open"];
    let (mut review, startup) = harness::start(&pair, temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;

    assert_eq!(version.number, 1);
    assert_eq!(paths_of(&version), Vec::<String>::new());
    assert_eq!(version.base_oid, base_oid.to_string());
    assert_eq!(version.head_oid, stale_oid.to_string());
    assert_eq!(
        version.merge_base_oid, version.head_oid,
        "a Head behind its Base is its own merge base"
    );
    assert_eq!(
        startup.first().map(String::as_str),
        Some(format!("Reviewing {}...{STALE}", repository::MAIN).as_str())
    );

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
