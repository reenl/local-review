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

fn assert_pair(
    directory: &Path,
    args: &[&str],
    base: &str,
    head: &str,
    source: Option<&str>,
    environment: &[(&str, &str)],
) -> TestResult {
    let (mut review, startup) =
        harness::start_with_environment(args, directory, None, environment)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    assert_eq!(version.base_ref, base);
    assert_eq!(version.head_ref, head);
    assert_eq!(version.base_guess.as_deref(), source);
    assert_eq!(startup.first(), Some(&format!("Reviewing {base}...{head}")));
    assert!(
        startup.contains(&format!(
            "Diff version 1: Base {base} ({}); Head {head} ({}); merge base {}",
            version.base_oid, version.head_oid, version.merge_base_oid
        )),
        "{startup:?}"
    );
    if let Some(source) = source {
        assert!(startup.contains(&format!("Base guessed from {source}: {base}")));
    } else {
        assert!(!startup.iter().any(|line| line.starts_with("Base guessed")));
    }
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn base_follows_origin_head_then_configuration_then_main_then_master() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let directory = temporary.path();
    let repo = repository::review_repository(directory)?;
    repo.config()?.set_str("init.defaultBranch", "configured")?;
    let main = repository::tip(&repo, "main")?;
    repository::branch_at(&repo, "configured", main)?;
    repo.reference("refs/remotes/origin/trunk", main, true, "origin trunk")?;
    repo.reference_symbolic(
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/trunk",
        true,
        "origin default",
    )?;
    assert_pair(
        directory,
        &["--no-open"],
        "origin/trunk",
        "feature",
        Some("refs/remotes/origin/HEAD"),
        &[],
    )?;
    repo.find_reference("refs/remotes/origin/HEAD")?.delete()?;
    assert_pair(
        directory,
        &["--no-open"],
        "configured",
        "feature",
        Some("init.defaultBranch"),
        &[],
    )?;
    repo.config()?
        .set_str("init.defaultBranch", "does-not-exist")?;
    assert_pair(
        directory,
        &["--no-open"],
        "main",
        "feature",
        Some("main fallback"),
        &[],
    )?;
    repo.find_branch("main", git2::BranchType::Local)?
        .rename("master", false)?;
    assert_pair(
        directory,
        &["--no-open"],
        "master",
        "feature",
        Some("master fallback"),
        &[],
    )
}

#[test]
fn base_configuration_obeys_worktree_local_global_and_system_precedence() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let directory = temporary.path();
    let repo = repository::review_repository(directory)?;
    let main = repository::tip(&repo, "main")?;
    for name in ["worktree-base", "local-base", "global-base", "system-base"] {
        repository::branch_at(&repo, name, main)?;
    }
    let global = directory.join("global-config");
    let system = directory.join("system-config");
    std::fs::write(&global, "[init]\n defaultBranch = global-base\n")?;
    std::fs::write(&system, "[init]\n defaultBranch = system-base\n")?;
    let environment = [
        (
            "GIT_CONFIG_GLOBAL",
            global.to_str().ok_or("global path is not UTF-8")?,
        ),
        (
            "GIT_CONFIG_SYSTEM",
            system.to_str().ok_or("system path is not UTF-8")?,
        ),
        ("GIT_CONFIG_NOSYSTEM", "0"),
        (
            "XDG_CONFIG_HOME",
            directory
                .to_str()
                .ok_or("configuration path is not UTF-8")?,
        ),
    ];
    repo.config()?
        .set_str("extensions.worktreeConfig", "true")?;
    repo.config()?.set_str("init.defaultBranch", "local-base")?;
    let worktree = repo.path().join("config.worktree");
    std::fs::write(&worktree, "[init]\n defaultBranch = worktree-base\n")?;
    assert_pair(
        directory,
        &["--no-open"],
        "worktree-base",
        "feature",
        Some("init.defaultBranch"),
        &environment,
    )?;
    std::fs::remove_file(worktree)?;
    assert_pair(
        directory,
        &["--no-open"],
        "local-base",
        "feature",
        Some("init.defaultBranch"),
        &environment,
    )?;
    repo.config()?.remove("init.defaultBranch")?;
    assert_pair(
        directory,
        &["--no-open"],
        "global-base",
        "feature",
        Some("init.defaultBranch"),
        &environment,
    )?;
    std::fs::write(&global, "")?;
    assert_pair(
        directory,
        &["--no-open"],
        "system-base",
        "feature",
        Some("init.defaultBranch"),
        &environment,
    )
}

#[test]
fn explicit_refs_and_commit_ids_override_the_base_guess() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let directory = temporary.path();
    let repo = repository::review_repository(directory)?;
    for args in [
        vec!["feature", "main", "--no-open"],
        vec!["--head", "feature", "--base", "main", "--no-open"],
        vec!["feature", "--base", "main", "--no-open"],
    ] {
        assert_pair(directory, &args, "main", "feature", None, &[])?;
    }
    let base = repository::tip(&repo, "main")?.to_string();
    let head = repository::tip(&repo, "feature")?.to_string();
    assert_pair(
        directory,
        &[&head, &base, "--no-open"],
        &base,
        &head,
        None,
        &[],
    )
}

#[test]
fn a_detached_head_reviews_its_commit_with_a_plain_notice() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    let head = repository::tip(&repo, "feature")?;
    repo.set_head_detached(head)?;
    let (mut review, startup) =
        harness::start(&["--base", "main", "--no-open"], temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    assert_eq!(version.head_oid, head.to_string());
    assert_eq!(version.head_ref, "HEAD");
    assert!(
        startup
            .iter()
            .any(|line| line.starts_with("Head is detached;"))
    );
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
