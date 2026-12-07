#[path = "common/diff_version.rs"]
mod diff_version;
#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/response.rs"]
mod response;
#[path = "common/rows.rs"]
mod rows;

use review::DiffFile;
use review::Side;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const ADDED_PATH: &str = "notes/arriving.md";
const ADDED_TEXT: &str = "a line that was not there\na second new line\n";

fn file_at<'a>(files: &'a [DiffFile], path: &str) -> Result<&'a DiffFile, Box<dyn Error>> {
    files
        .iter()
        .find(|file| file.path == path)
        .ok_or_else(|| format!("{path} did not arrive").into())
}

fn hunk_starts(file: &DiffFile) -> Vec<(i32, i32)> {
    file.hunks
        .iter()
        .map(|hunk| (hunk.old_start, hunk.new_start))
        .collect()
}

#[test]
fn an_added_file_reviews_with_rows_on_the_head_side_only() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    repository::write_file(temporary.path(), ADDED_PATH, ADDED_TEXT)?;
    repository::commit(&repository, repository::FEATURE, "a file joins the plan")?;

    let pair = [repository::FEATURE, repository::MAIN, "--no-open"];
    let (mut review, _) = harness::start(&pair, temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    let added = file_at(&version.files, ADDED_PATH)?;

    assert_eq!(added.old_path, None);
    assert_eq!(added.base_text, "");
    assert_eq!(added.head_text, ADDED_TEXT);
    assert_eq!(hunk_starts(added), vec![(0, 1)]);

    let every_row = rows::in_order(added);
    assert_eq!(
        every_row,
        vec![
            (
                None,
                Some(1),
                Side::Head,
                "a line that was not there".to_owned()
            ),
            (None, Some(2), Side::Head, "a second new line".to_owned()),
        ]
    );
    assert!(
        every_row.iter().all(|row| row.0.is_none()),
        "an added file was given Base lines"
    );

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn a_deleted_file_reviews_with_rows_on_the_base_side_only() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    std::fs::remove_file(temporary.path().join(repository::PLAN_PATH))?;
    repository::commit(&repository, repository::FEATURE, "the plan thrown away")?;

    let pair = [repository::FEATURE, repository::MAIN, "--no-open"];
    let (mut review, _) = harness::start(&pair, temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    let deleted = file_at(&version.files, repository::PLAN_PATH)?;

    assert_eq!(deleted.old_path, None);
    assert_eq!(deleted.base_text, repository::PLAN_BASE_TEXT);
    assert_eq!(deleted.head_text, "");
    assert_eq!(hunk_starts(deleted), vec![(1, 0)]);

    let every_row = rows::in_order(deleted);
    assert_eq!(every_row.len(), 18);
    assert_eq!(
        every_row.first(),
        Some(&(Some(1), None, Side::Base, "l01".to_owned()))
    );
    assert_eq!(
        every_row.last(),
        Some(&(Some(18), None, Side::Base, "l18".to_owned()))
    );
    assert!(
        every_row.iter().all(|row| row.1.is_none()),
        "a deleted file was given Head lines"
    );

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
