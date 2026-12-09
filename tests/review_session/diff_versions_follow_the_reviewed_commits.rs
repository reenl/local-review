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
