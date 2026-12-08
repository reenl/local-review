#[path = "common/diff_version.rs"]
mod diff_version;
#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/response.rs"]
mod response;

use std::error::Error;
use std::path::Path;

type TestResult = Result<(), Box<dyn Error>>;

fn linked_worktree(
    repo: &git2::Repository,
    name: &str,
    branch: &str,
    directory: &Path,
) -> TestResult {
    let reference = repo.find_reference(&format!("refs/heads/{branch}"))?;
    let mut options = git2::WorktreeAddOptions::new();
    options.reference(Some(&reference));
    repo.worktree(name, directory, Some(&options))?;
    Ok(())
}

#[test]
fn linked_worktrees_resolve_the_same_base_and_serve_the_same_diff_version_on_distinct_ports()
-> TestResult {
    let temporary = tempfile::tempdir()?;
    let main = temporary.path().join("clone");
    let repo = repository::review_repository(&main)?;
    let head = repository::tip(&repo, "feature")?;
    repository::branch_at(&repo, "second-feature", head)?;
    repository::switch(&repo, "main")?;
    let first = temporary.path().join("first");
    let second = temporary.path().join("second");
    linked_worktree(&repo, "first", "feature", &first)?;
    linked_worktree(&repo, "second", "second-feature", &second)?;
    let base = repository::tip(&repo, "main")?;
    repo.reference("refs/remotes/origin/trunk", base, true, "origin trunk")?;
    repo.reference_symbolic(
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/trunk",
        true,
        "origin default",
    )?;
    let (mut clone_review, startup) =
        harness::start(&["--head", "feature", "--no-open"], &main, None)?;
    let mut expected = diff_version::fetch_diff_version(&clone_review.origin, "latest")?;
    assert_eq!(expected.base_ref, "origin/trunk");
    assert_eq!(expected.base_oid, base.to_string());
    assert_eq!(expected.head_ref, "feature");
    assert_eq!(expected.head_oid, head.to_string());
    assert_eq!(expected.merge_base_oid, base.to_string());
    assert_eq!(expected.files.len(), 1);
    assert_eq!(
        expected.files.first().map(|file| file.path.as_str()),
        Some(repository::PLAN_PATH)
    );
    let (mut first_review, first_startup) = harness::start(&["--no-open"], &first, None)?;
    let (mut second_review, _) = harness::start(&["--no-open"], &second, None)?;
    assert_eq!(startup, first_startup);
    assert_ne!(clone_review.origin, first_review.origin);
    assert_ne!(clone_review.origin, second_review.origin);
    assert_ne!(first_review.origin, second_review.origin);
    assert_eq!(
        diff_version::fetch_diff_version(&first_review.origin, "latest")?,
        expected
    );
    expected.head_ref = "second-feature".to_owned();
    assert_eq!(
        diff_version::fetch_diff_version(&second_review.origin, "latest")?,
        expected
    );
    for review in [&mut clone_review, &mut first_review, &mut second_review] {
        review.interrupt()?;
        assert_eq!(review.wait()?.code(), Some(130));
    }
    Ok(())
}

#[test]
fn a_linked_worktree_uses_its_own_base_configuration_from_a_subdirectory() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let main = temporary.path().join("clone");
    let repo = repository::review_repository(&main)?;
    let base = repository::tip(&repo, "main")?;
    repository::branch_at(&repo, "configured-base", base)?;
    repository::switch(&repo, "main")?;
    let linked = temporary.path().join("linked");
    linked_worktree(&repo, "linked", "feature", &linked)?;
    repo.config()?.set_bool("extensions.worktreeConfig", true)?;
    repo.config()?.set_str("init.defaultBranch", "main")?;
    let linked_repo = git2::Repository::open(&linked)?;
    std::fs::write(
        linked_repo.path().join("config.worktree"),
        "[init]\n defaultBranch = configured-base\n",
    )?;
    let (mut main_review, _) = harness::start(&["--head", "feature", "--no-open"], &main, None)?;
    let mut expected = diff_version::fetch_diff_version(&main_review.origin, "latest")?;
    assert_eq!(expected.base_ref, "main");
    let (mut linked_review, startup) = harness::start(&["--no-open"], &linked.join("notes"), None)?;
    assert!(startup.contains(&"Base guessed from init.defaultBranch: configured-base".to_owned()));
    expected.base_ref = "configured-base".to_owned();
    assert_eq!(
        diff_version::fetch_diff_version(&linked_review.origin, "latest")?,
        expected
    );
    for review in [&mut main_review, &mut linked_review] {
        review.interrupt()?;
        assert_eq!(review.wait()?.code(), Some(130));
    }
    Ok(())
}
