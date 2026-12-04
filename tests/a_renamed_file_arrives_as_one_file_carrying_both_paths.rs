#[path = "common/diff_version.rs"]
mod diff_version;
#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/response.rs"]
mod response;

use review::DiffFile;
use review::Side;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const NEW_PATH: &str = "docs/plan.md";

fn rows_of(file: &DiffFile) -> Vec<(Option<i32>, Option<i32>, Side, String)> {
    file.hunks
        .iter()
        .flat_map(|hunk| {
            hunk.rows
                .iter()
                .map(|row| (row.old_line, row.new_line, row.side(), row.text.clone()))
        })
        .collect()
}

#[test]
fn a_renamed_file_arrives_as_one_file_carrying_both_paths() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    std::fs::create_dir_all(temporary.path().join("docs"))?;
    std::fs::rename(
        temporary.path().join(repository::PLAN_PATH),
        temporary.path().join(NEW_PATH),
    )?;
    repository::commit(&repository, repository::FEATURE, "the plan moved")?;
    let base_oid = repository::tip(&repository, repository::MAIN)?;
    let head_oid = repository::tip(&repository, repository::FEATURE)?;

    let pair = [repository::FEATURE, repository::MAIN, "--no-open"];
    let (mut review, _) = harness::start(&pair, temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;

    assert_eq!(version.base_oid, base_oid.to_string());
    assert_eq!(version.head_oid, head_oid.to_string());
    assert_eq!(version.files.len(), 1, "the rename arrived as {version:?}");

    let plan = version
        .files
        .first()
        .ok_or("the Diff version carried no files")?;
    assert_eq!(plan.path, NEW_PATH);
    assert_eq!(plan.old_path.as_deref(), Some(repository::PLAN_PATH));
    assert_eq!(plan.base_text, repository::PLAN_BASE_TEXT);
    assert_eq!(plan.head_text, repository::PLAN_HEAD_TEXT);
    assert_eq!(
        rows_of(plan),
        vec![
            (Some(14), Some(14), Side::Head, "l14".to_owned()),
            (Some(15), Some(15), Side::Head, "l15".to_owned()),
            (Some(16), Some(16), Side::Head, "l16".to_owned()),
            (Some(17), None, Side::Base, "l17".to_owned()),
            (None, Some(17), Side::Head, "l17 changed".to_owned()),
            (Some(18), Some(18), Side::Head, "l18".to_owned()),
        ]
    );

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}
