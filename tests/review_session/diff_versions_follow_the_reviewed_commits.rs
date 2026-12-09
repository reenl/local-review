#[path = "../common/repository.rs"]
mod repository;

use super::{ReviewSession, VersionSelector};
use std::error::Error;
use std::path::Path;
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

fn start(directory: &Path) -> Result<ReviewSession, Box<dyn Error>> {
    let pair = crate::diff::resolve_pair(directory, repository::FEATURE, Some(repository::MAIN))?;
    Ok(ReviewSession::start(
        directory,
        pair,
        "127.0.0.1:0".parse()?,
    )?)
}

async fn poll(session: &ReviewSession) {
    tokio::select! {
        () = session.poll() => {}
        () = tokio::time::sleep(Duration::from_millis(2100)) => {}
    }
}

#[tokio::test]
async fn advancing_only_base_keeps_the_diff_version_and_offers_unchanged() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let session = start(temporary.path())?;
    let offers = session.offers();
    let original = session
        .diff_version(VersionSelector::Latest)
        .ok_or("no Diff version")?;
    assert_eq!(original.number, 1);

    repository::switch(&repository, repository::MAIN)?;
    repository::write_file(temporary.path(), "base.txt", "unrelated work\n")?;
    let base = repository::commit(&repository, repository::MAIN, "Base advances")?;
    assert_ne!(base.to_string(), original.base_oid);
    poll(&session).await;

    assert_eq!(
        session.diff_version(VersionSelector::Latest),
        Some(original.clone())
    );
    assert_eq!(
        session.diff_version(VersionSelector::Number(1)),
        Some(original.clone())
    );
    assert!(session.diff_version(VersionSelector::Number(2)).is_none());
    assert!(!offers.has_changed()?);

    repository::switch(&repository, repository::FEATURE)?;
    let head = repository::commit(&repository, repository::FEATURE, "Head advances")?;
    poll(&session).await;

    let newer = session
        .diff_version(VersionSelector::Latest)
        .ok_or("no newer Diff version")?;
    assert_eq!(newer.number, 2);
    assert_eq!(newer.base_oid, base.to_string());
    assert_eq!(newer.head_oid, head.to_string());
    assert_eq!(newer.merge_base_oid, original.merge_base_oid);
    assert_eq!(newer.files, original.files);
    assert!(offers.has_changed()?);
    assert_eq!(*offers.borrow(), 2);
    assert_eq!(
        session.diff_version(VersionSelector::Number(1)),
        Some(original)
    );
    Ok(())
}

#[tokio::test]
async fn moving_the_merge_base_with_head_fixed_offers_a_new_immutable_diff_version() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let session = start(temporary.path())?;
    let mut offers = session.offers();
    let original = session
        .diff_version(VersionSelector::Latest)
        .ok_or("no Diff version")?;
    let first = session.open_client(Some(1))?;
    let second = session.open_client(Some(1))?;

    let mut base_ref = repository.find_reference("refs/heads/main")?;
    base_ref = base_ref.set_target(original.head_oid.parse()?, "Base includes Head")?;
    poll(&session).await;

    let newer = session
        .diff_version(VersionSelector::Latest)
        .ok_or("no newer Diff version")?;
    assert_eq!(newer.number, 2);
    assert_eq!(newer.base_oid, original.head_oid);
    assert_eq!(newer.head_oid, original.head_oid);
    assert_eq!(newer.merge_base_oid, original.head_oid);
    assert_eq!(newer.files, Vec::<crate::protocol::DiffFile>::new());
    assert!(offers.has_changed()?);
    assert_eq!(*offers.borrow_and_update(), 2);
    session.accept_diff_version(&first.id, 2)?;
    assert_eq!(session.client_version(&first.id), Some(2));
    assert_eq!(session.client_version(&second.id), Some(1));

    base_ref.set_target(
        original.base_oid.parse()?,
        "Base returns to its earlier commit",
    )?;
    poll(&session).await;

    let returned = session
        .diff_version(VersionSelector::Latest)
        .ok_or("no returned Diff version")?;
    assert_eq!(returned.number, 3);
    assert_eq!(returned.base_oid, original.base_oid);
    assert_eq!(returned.head_oid, original.head_oid);
    assert_eq!(returned.merge_base_oid, original.merge_base_oid);
    assert_eq!(returned.files, original.files);
    assert!(offers.has_changed()?);
    assert_eq!(*offers.borrow_and_update(), 3);
    assert_eq!(
        session.diff_version(VersionSelector::Number(1)),
        Some(original)
    );
    assert_eq!(
        session.diff_version(VersionSelector::Number(2)),
        Some(newer)
    );
    assert_eq!(session.client_version(&first.id), Some(2));
    assert_eq!(session.client_version(&second.id), Some(1));
    poll(&session).await;
    assert!(!offers.has_changed()?);
    assert!(session.diff_version(VersionSelector::Number(4)).is_none());
    Ok(())
}

#[tokio::test]
async fn uncommitted_edits_leave_the_diff_version_and_offers_unchanged() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let session = start(temporary.path())?;
    let offers = session.offers();
    let original = session
        .diff_version(VersionSelector::Latest)
        .ok_or("no Diff version")?;

    repository::write_file(
        temporary.path(),
        repository::PLAN_PATH,
        "uncommitted plan\n",
    )?;
    repository::write_file(temporary.path(), "untracked.txt", "untracked work\n")?;
    let mut index = repository.index()?;
    index.add_path(Path::new(repository::PLAN_PATH))?;
    index.write()?;
    poll(&session).await;

    assert_eq!(
        session.diff_version(VersionSelector::Latest),
        Some(original.clone())
    );
    assert_eq!(
        session.diff_version(VersionSelector::Number(1)),
        Some(original)
    );
    assert!(!offers.has_changed()?);
    assert!(session.diff_version(VersionSelector::Number(2)).is_none());
    Ok(())
}

#[tokio::test]
async fn a_newer_diff_version_is_offered_without_reading_its_tree() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let session = start(temporary.path())?;
    let offers = session.offers();
    repository::write_file(temporary.path(), repository::PLAN_PATH, "a newer plan\n")?;
    let head = repository::commit(&repository, repository::FEATURE, "a newer plan")?;
    let tree = repository.find_commit(head)?.tree_id().to_string();
    let (prefix, suffix) = tree.split_at(2);
    let object = repository.path().join("objects").join(prefix).join(suffix);
    let hidden = temporary.path().join("offered-tree");
    std::fs::rename(&object, &hidden)?;

    poll(&session).await;

    assert_eq!(*offers.borrow(), 2);
    let client = session.open_client(Some(2))?;
    session.accept_diff_version(&client.id, 2)?;
    poll(&session).await;
    assert_eq!(*offers.borrow(), 2);
    assert!(session.diff_version(VersionSelector::Number(2)).is_none());

    std::fs::rename(&hidden, &object)?;
    let fetched = session
        .diff_version(VersionSelector::Number(2))
        .ok_or("no fetched Diff version")?;
    assert_eq!(fetched.head_oid, head.to_string());
    assert_eq!(
        fetched.files.first().ok_or("no changed file")?.head_text,
        "a newer plan\n"
    );

    std::fs::rename(&object, &hidden)?;
    assert_eq!(
        session.diff_version(VersionSelector::Number(2)),
        Some(fetched)
    );
    Ok(())
}

#[tokio::test]
async fn the_first_fetch_uses_the_commits_recorded_when_the_diff_version_was_offered() -> TestResult
{
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let session = start(temporary.path())?;
    let original = session
        .diff_version(VersionSelector::Number(1))
        .ok_or("no initial Diff version")?;

    repository::write_file(
        temporary.path(),
        repository::PLAN_PATH,
        "the offered plan\n",
    )?;
    let offered_head = repository::commit(&repository, repository::FEATURE, "the offered plan")?;
    poll(&session).await;
    assert_eq!(*session.offers().borrow(), 2);

    repository::switch(&repository, repository::MAIN)?;
    repository::write_file(temporary.path(), "base.txt", "unrelated work\n")?;
    let latest_base = repository::commit(&repository, repository::MAIN, "Base advances")?;
    repository::switch(&repository, repository::FEATURE)?;
    repository::write_file(temporary.path(), repository::PLAN_PATH, "the latest plan\n")?;
    let latest_head = repository::commit(&repository, repository::FEATURE, "the latest plan")?;
    poll(&session).await;
    assert_eq!(*session.offers().borrow(), 3);

    let offered = session
        .diff_version(VersionSelector::Number(2))
        .ok_or("no offered Diff version")?;
    assert_eq!(offered.base_oid, original.base_oid);
    assert_eq!(offered.head_oid, offered_head.to_string());
    assert_eq!(offered.merge_base_oid, original.merge_base_oid);
    assert_eq!(
        offered.files.first().ok_or("no offered file")?.head_text,
        "the offered plan\n"
    );

    let latest = session
        .diff_version(VersionSelector::Latest)
        .ok_or("no latest Diff version")?;
    assert_eq!(latest.number, 3);
    assert_eq!(latest.base_oid, latest_base.to_string());
    assert_eq!(latest.head_oid, latest_head.to_string());
    assert_eq!(
        latest.files.first().ok_or("no latest file")?.head_text,
        "the latest plan\n"
    );
    assert_eq!(
        session.diff_version(VersionSelector::Number(1)),
        Some(original)
    );
    assert_eq!(
        session.diff_version(VersionSelector::Number(2)),
        Some(offered)
    );
    Ok(())
}

#[tokio::test]
async fn line_comments_use_only_fetched_diff_versions() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let session = start(temporary.path())?;
    repository::write_file(temporary.path(), repository::PLAN_PATH, "a newer plan\n")?;
    repository::commit(&repository, repository::FEATURE, "a newer plan")?;
    poll(&session).await;

    let request = crate::protocol::WriteLineComment {
        diff_version: 2,
        anchor: Some(crate::protocol::Anchor {
            path: repository::PLAN_PATH.to_owned(),
            side: crate::protocol::Side::Head.into(),
            start_line: 1,
            end_line: 1,
        }),
        body: "Clarify the plan".to_owned(),
    };
    assert!(session.write_line_comment(request.clone()).is_err());
    assert!(session.review_comments_at(2).is_err());

    let fetched = session
        .diff_version(VersionSelector::Number(2))
        .ok_or("no fetched Diff version")?;
    assert_eq!(fetched.number, 2);
    let captured = session.write_line_comment(request)?;
    assert_eq!(captured.quoted_text, "a newer plan\n");
    assert_eq!(session.review_comments_at(2)?.line_comments.len(), 1);
    Ok(())
}
