#[path = "common/feedback.rs"]
mod feedback;
#[path = "common/repository.rs"]
mod repository;

use git2::Repository;
use prost::Message;
use reqwest::blocking::Client;
use review::GenericComment;
use review::Judgment;
use review::JudgmentKind;
use std::error::Error;
use std::process::ExitCode;

type TestResult = Result<(), Box<dyn Error>>;

fn finish(
    running: &feedback::ReviewRun,
    kind: JudgmentKind,
) -> Result<feedback::CompletedReview, Box<dyn Error>> {
    let response = Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?
        .post(format!("{}/api/judgment", running.origin))
        .header("content-type", "application/x-protobuf")
        .body(
            Judgment {
                diff_version: None,
                kind: kind.into(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    let completed = running.finish()?;
    assert!(completed.errors.is_empty(), "{:?}", completed.errors);
    Ok(completed)
}

fn push_to_local_origin() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    let remote_dir = tempfile::tempdir()?;
    let remote = Repository::init_bare(remote_dir.path())?;
    repo.remote("origin", "https://github.com/example/local-review.git")?;
    repo.remote_set_pushurl(
        "origin",
        Some(remote_dir.path().to_str().ok_or("non-UTF8 remote path")?),
    )?;
    let reviewed = repository::tip(&repo, repository::FEATURE)?;
    let running = feedback::start(temporary.path())?;
    let captured = Client::new()
        .post(format!("{}/api/generic-comment", running.origin))
        .header("content-type", "application/x-protobuf")
        .body(
            GenericComment {
                thread: None,
                body: "Follow up after approval.".to_owned(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(captured.status().as_u16(), 200);
    let completed = finish(&running, JudgmentKind::Approve)?;
    assert_eq!(completed.exit, ExitCode::SUCCESS);
    assert!(
        completed
            .lines
            .join("\n")
            .contains("# Approve; branch pushed to origin"),
        "{}",
        completed.lines.join("\n")
    );
    let markdown = completed.lines.join("\n");
    assert!(markdown.contains("follow-up work"), "{markdown}");
    assert!(markdown.contains("Follow up after approval."), "{markdown}");
    assert!(
        markdown.contains("https://github.com/example/local-review/compare/feature?expand=1"),
        "{markdown}"
    );
    assert_eq!(
        remote.find_reference("refs/heads/feature")?.target(),
        Some(reviewed)
    );
    Ok(())
}

fn refuse_to_force_or_push_unreviewed_commits() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    let remote_dir = tempfile::tempdir()?;
    let remote = Repository::init_bare(remote_dir.path())?;
    repo.remote(
        "origin",
        remote_dir.path().to_str().ok_or("non-UTF8 remote path")?,
    )?;
    let signature = git2::Signature::now("Other reviewer", "other@example.com")?;
    let tree = remote.treebuilder(None)?.write()?;
    let tree = remote.find_tree(tree)?;
    let remote_head = remote.commit(
        Some("refs/heads/feature"),
        &signature,
        &signature,
        "unrelated work",
        &tree,
        &[],
    )?;
    {
        let running = feedback::start(temporary.path())?;
        let completed = finish(&running, JudgmentKind::Approve)?;
        assert_eq!(completed.exit, ExitCode::SUCCESS);
        assert!(
            completed
                .lines
                .join("\n")
                .contains("push refused (non-fast-forward)")
        );
        assert_eq!(
            remote.find_reference("refs/heads/feature")?.target(),
            Some(remote_head)
        );
    }
    let running = feedback::start(temporary.path())?;
    repository::write_file(temporary.path(), repository::PLAN_PATH, "unreviewed work\n")?;
    repository::commit(
        &repo,
        repository::FEATURE,
        "changed after the Review opened",
    )?;
    let completed = finish(&running, JudgmentKind::Approve)?;
    assert_eq!(completed.exit, ExitCode::SUCCESS);
    assert!(
        completed
            .lines
            .join("\n")
            .contains("push skipped (Head changed since review)")
    );
    assert_eq!(
        remote.find_reference("refs/heads/feature")?.target(),
        Some(remote_head)
    );
    Ok(())
}

fn fix_review_comments_does_not_push() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    let remote_dir = tempfile::tempdir()?;
    let remote = Repository::init_bare(remote_dir.path())?;
    repo.remote(
        "origin",
        remote_dir.path().to_str().ok_or("non-UTF8 remote path")?,
    )?;
    let running = feedback::start(temporary.path())?;
    let response = Client::new()
        .post(format!("{}/api/generic-comment", running.origin))
        .header("content-type", "application/x-protobuf")
        .body(
            GenericComment {
                thread: None,
                body: "Revise the approach.".to_owned(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(
        finish(&running, JudgmentKind::FixReviewComments)?.exit,
        ExitCode::from(10)
    );
    assert!(remote.find_reference("refs/heads/feature").is_err());
    Ok(())
}

#[test]
fn approve_pushes_only_the_reviewed_head_without_force_and_fix_never_pushes() -> TestResult {
    push_to_local_origin()?;
    refuse_to_force_or_push_unreviewed_commits()?;
    fix_review_comments_does_not_push()?;
    Ok(())
}
