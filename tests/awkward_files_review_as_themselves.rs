#[path = "common/diff_version.rs"]
mod diff_version;
#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/response.rs"]
mod response;

use std::error::Error;
use std::fmt::Write;

type TestResult = Result<(), Box<dyn Error>>;

fn file_on_both_sides(
    path: &std::path::Path,
    repository: &git2::Repository,
    name: &str,
    content: &[u8],
) -> TestResult {
    std::fs::write(path.join(name), content)?;
    let base = repository::commit(repository, repository::MAIN, "the file before its change")?;
    repository
        .find_reference("refs/heads/feature")?
        .set_target(base, "start the change")?;
    Ok(())
}

#[test]
fn a_modified_binary_file_carries_blob_identity_instead_of_text() -> TestResult {
    review_change(
        |path, repository| {
            file_on_both_sides(path, repository, "image.bin", b"\0\xffbefore")?;
            std::fs::write(path.join("image.bin"), b"\0\xfeafter")?;
            Ok(())
        },
        |version| {
            let file = version
                .files
                .first()
                .ok_or("the binary file did not arrive")?;
            assert_eq!(version.files.len(), 1);
            assert!(file.binary);
            assert_eq!(file.base_text, "");
            assert_eq!(file.head_text, "");
            assert!(file.hunks.is_empty(), "unexpected hunks: {:?}", file.hunks);
            assert!(
                file.context_gaps.is_empty(),
                "unexpected context_gaps: {:?}",
                file.context_gaps
            );
            assert_eq!((file.base_mode, file.head_mode), (0o100_644, 0o100_644));
            assert_eq!(
                file.base_blob_oid,
                git2::Oid::hash_object(git2::ObjectType::Blob, b"\0\xffbefore")?.to_string()
            );
            assert_eq!(
                file.head_blob_oid,
                git2::Oid::hash_object(git2::ObjectType::Blob, b"\0\xfeafter")?.to_string()
            );
            assert!(!file.base_no_newline);
            assert!(!file.head_no_newline);
            Ok(())
        },
    )
}

#[test]
fn a_binary_deletion_still_reviews_as_a_binary_file() -> TestResult {
    review_change(
        |path, repository| {
            file_on_both_sides(path, repository, "image.bin", b"\0\xffbefore")?;
            std::fs::remove_file(path.join("image.bin"))?;
            Ok(())
        },
        |version| {
            let file = version
                .files
                .first()
                .ok_or("the binary deletion did not arrive")?;
            assert!(file.binary);
            assert_eq!((file.base_mode, file.head_mode), (0o100_644, 0));
            assert_eq!(file.base_text, "");
            assert_eq!(file.head_text, "");
            assert!(file.hunks.is_empty(), "unexpected hunks: {:?}", file.hunks);
            Ok(())
        },
    )
}

#[test]
fn a_binary_rename_is_named_without_decoding_its_content() -> TestResult {
    review_change(
        |path, repository| {
            file_on_both_sides(path, repository, "before.bin", b"\0\xffbefore")?;
            std::fs::rename(path.join("before.bin"), path.join("after.bin"))?;
            Ok(())
        },
        |version| {
            assert_eq!(version.files.len(), 1);
            let file = version
                .files
                .first()
                .ok_or("the binary rename did not arrive")?;
            assert!(file.binary);
            assert_eq!(file.old_path.as_deref(), Some("before.bin"));
            assert_eq!(file.path, "after.bin");
            assert_eq!(file.base_text, "");
            assert_eq!(file.head_text, "");
            assert!(file.hunks.is_empty(), "unexpected hunks: {:?}", file.hunks);
            Ok(())
        },
    )
}

#[test]
fn a_deleted_empty_file_has_no_line_coordinates() -> TestResult {
    review_change(
        |path, repository| {
            file_on_both_sides(path, repository, "empty", b"")?;
            std::fs::remove_file(path.join("empty"))?;
            Ok(())
        },
        |version| {
            let file = version
                .files
                .first()
                .ok_or("the empty deletion did not arrive")?;
            assert_eq!((file.base_mode, file.head_mode), (0o100_644, 0));
            assert!(!file.binary);
            assert!(!file.base_no_newline);
            assert!(!file.head_no_newline);
            assert!(file.hunks.is_empty(), "unexpected hunks: {:?}", file.hunks);
            assert!(
                file.context_gaps.is_empty(),
                "unexpected context_gaps: {:?}",
                file.context_gaps
            );
            Ok(())
        },
    )
}

#[test]
fn adding_a_final_newline_keeps_one_line_on_each_side() -> TestResult {
    review_change(
        |path, repository| {
            file_on_both_sides(path, repository, "last.txt", b"last line")?;
            std::fs::write(path.join("last.txt"), b"last line\n")?;
            Ok(())
        },
        |version| {
            let file = version
                .files
                .first()
                .ok_or("the newline change did not arrive")?;
            assert!(file.base_no_newline);
            assert!(!file.head_no_newline);
            let rows: Vec<_> = file
                .hunks
                .iter()
                .flat_map(|hunk| &hunk.rows)
                .map(|row| (row.old_line, row.new_line, row.side(), row.text.as_str()))
                .collect();
            assert_eq!(
                rows,
                vec![
                    (Some(1), None, review::Side::Base, "last line"),
                    (None, Some(1), review::Side::Head, "last line"),
                ]
            );
            Ok(())
        },
    )
}

fn review_change(
    change: impl FnOnce(&std::path::Path, &git2::Repository) -> TestResult,
    check: impl FnOnce(review::DiffVersion) -> TestResult,
) -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    change(temporary.path(), &repository)?;
    repository::commit(&repository, repository::FEATURE, "the awkward file changed")?;
    let pair = [repository::FEATURE, repository::MAIN, "--no-open"];
    let (mut review, _) = harness::start(&pair, temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    let result = check(version);
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    result
}

#[test]
fn a_mode_only_change_keeps_both_modes_without_inventing_rows() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    review_change(
        |path, _| {
            repository::write_file(path, repository::PLAN_PATH, repository::PLAN_BASE_TEXT)?;
            std::fs::set_permissions(
                path.join(repository::PLAN_PATH),
                std::fs::Permissions::from_mode(0o755),
            )?;
            Ok(())
        },
        |version| {
            let file = version
                .files
                .first()
                .ok_or("the mode change did not arrive")?;
            assert_eq!(version.files.len(), 1);
            assert_eq!((file.base_mode, file.head_mode), (0o100_644, 0o100_755));
            assert_eq!(file.base_text, file.head_text);
            assert!(!file.binary);
            assert!(file.hunks.is_empty(), "unexpected hunks: {:?}", file.hunks);
            Ok(())
        },
    )
}

#[test]
fn an_empty_file_has_no_line_coordinates_on_either_side() -> TestResult {
    review_change(
        |path, _| repository::write_file(path, "empty", ""),
        |version| {
            let file = version
                .files
                .iter()
                .find(|file| file.path == "empty")
                .ok_or("the empty file did not arrive")?;
            assert_eq!((file.base_mode, file.head_mode), (0, 0o100_644));
            assert_eq!(file.base_text, "");
            assert_eq!(file.head_text, "");
            assert!(!file.binary);
            assert!(file.hunks.is_empty(), "unexpected hunks: {:?}", file.hunks);
            assert!(
                file.context_gaps.is_empty(),
                "unexpected context_gaps: {:?}",
                file.context_gaps
            );
            Ok(())
        },
    )
}

#[test]
fn a_nine_hundred_line_rename_reviews_as_one_file_without_changed_rows() -> TestResult {
    review_change(
        |path, repository| {
            let mut text = String::new();
            for line in 1..=900 {
                writeln!(text, "line {line}")?;
            }
            repository::write_file(path, "before", &text)?;
            let base = repository::commit(repository, repository::MAIN, "the long file")?;
            repository
                .find_reference("refs/heads/feature")?
                .set_target(base, "start the rename")?;
            std::fs::rename(path.join("before"), path.join("after"))?;
            Ok(())
        },
        |version| {
            assert_eq!(version.files.len(), 1);
            let file = version.files.first().ok_or("the rename did not arrive")?;
            assert_eq!(file.old_path.as_deref(), Some("before"));
            assert_eq!(file.path, "after");
            assert_eq!(file.head_text.lines().count(), 900);
            assert_eq!(file.base_text, file.head_text);
            assert!(file.hunks.is_empty(), "unexpected hunks: {:?}", file.hunks);
            Ok(())
        },
    )
}

#[test]
fn an_undetected_rename_reviews_as_a_deletion_and_an_addition() -> TestResult {
    review_change(
        |path, _| {
            std::fs::remove_file(path.join(repository::PLAN_PATH))?;
            repository::write_file(path, "replacement", "entirely different content\n")
        },
        |version| {
            assert_eq!(version.files.len(), 2);
            assert!(version.files.iter().all(|file| file.old_path.is_none()));
            let deleted = version
                .files
                .iter()
                .find(|file| file.path == repository::PLAN_PATH)
                .ok_or("missing deletion")?;
            let added = version
                .files
                .iter()
                .find(|file| file.path == "replacement")
                .ok_or("missing addition")?;
            assert_eq!((deleted.base_mode, deleted.head_mode), (0o100_644, 0));
            assert_eq!((added.base_mode, added.head_mode), (0, 0o100_644));
            assert!(
                deleted
                    .hunks
                    .iter()
                    .flat_map(|hunk| &hunk.rows)
                    .all(|row| row.new_line.is_none())
            );
            assert!(
                added
                    .hunks
                    .iter()
                    .flat_map(|hunk| &hunk.rows)
                    .all(|row| row.old_line.is_none())
            );
            Ok(())
        },
    )
}

#[test]
fn a_last_line_without_a_newline_keeps_its_side_and_coordinate() -> TestResult {
    review_change(
        |path, _| repository::write_file(path, repository::PLAN_PATH, "l01\nlast line"),
        |version| {
            let file = version.files.first().ok_or("the file did not arrive")?;
            let rows: Vec<_> = file.hunks.iter().flat_map(|hunk| &hunk.rows).collect();
            let last = rows.last().ok_or("the last line did not arrive")?;
            assert_eq!(
                (last.old_line, last.new_line, last.side()),
                (None, Some(2), review::Side::Head)
            );
            assert_eq!(last.text, "last line");
            assert_eq!(rows.len(), 19);
            assert!(!file.base_no_newline);
            assert!(file.head_no_newline);
            Ok(())
        },
    )
}

#[test]
fn a_binary_file_is_named_without_lossy_text_or_line_coordinates() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    std::fs::write(temporary.path().join("image.bin"), b"\0\xffimage")?;
    repository::commit(&repository, repository::FEATURE, "a binary file")?;
    let pair = [repository::FEATURE, repository::MAIN, "--no-open"];
    let (mut review, _) = harness::start(&pair, temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    let file = version
        .files
        .iter()
        .find(|file| file.path == "image.bin")
        .ok_or("the binary file did not arrive")?;
    assert!(file.binary);
    assert_eq!(file.base_text, "");
    assert_eq!(file.head_text, "");
    assert!(file.hunks.is_empty(), "unexpected hunks: {:?}", file.hunks);
    assert!(
        file.context_gaps.is_empty(),
        "unexpected context_gaps: {:?}",
        file.context_gaps
    );
    assert_eq!(file.base_mode, 0);
    assert_eq!(file.head_mode, 0o100_644);
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
