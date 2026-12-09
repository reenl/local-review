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

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\x0dIDAT\x78\x9c\x63\xf8\xcf\xc0\xf0\x1f\x00\x05\x00\x01\xff\x89\x99\x3d\x1d\x00\x00\x00\x00IEND\xae\x42\x60\x82";
const BLUE_PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\x0dIDAT\x78\x9c\x63\x60\x60\xf8\xff\x1f\x00\x03\x02\x01\xff\xe6\x77\x0b\xae\x00\x00\x00\x00IEND\xae\x42\x60\x82";

#[test]
fn a_png_keeps_both_committed_images_in_its_diff_version_after_deletion() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let path = temporary.path().join("image.png");
    std::fs::write(&path, PNG)?;
    let base = repository::commit(&repository, repository::MAIN, "the Base image")?;
    repository
        .find_reference("refs/heads/feature")?
        .set_target(base, "start the image change")?;
    std::fs::write(&path, BLUE_PNG)?;
    repository::commit(&repository, repository::FEATURE, "the Head image")?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    std::fs::write(&path, b"uncommitted image bytes")?;
    let version = diff_version::fetch_diff_version(&review.origin, "1")?;
    let file = version.files.first().ok_or("the PNG did not arrive")?;
    assert_eq!(version.files.len(), 1);
    assert_eq!(file.base_png, PNG);
    assert_eq!(file.head_png, BLUE_PNG);
    std::fs::remove_file(&path)?;
    repository::commit(&repository, repository::FEATURE, "the image deleted")?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let deleted = loop {
        let latest = diff_version::fetch_diff_version(&review.origin, "latest")?;
        if latest.number > 1 {
            break latest;
        }
        if std::time::Instant::now() >= deadline {
            return Err("the image deletion was not offered".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let file = deleted
        .files
        .first()
        .ok_or("the image deletion did not arrive")?;
    assert_eq!(file.base_png, PNG);
    assert_eq!(file.head_png, b"");
    assert_eq!(
        diff_version::fetch_diff_version(&review.origin, "1")?,
        version
    );
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn oversized_pngs_and_other_binaries_keep_the_binary_fallback() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    let mut oversized = PNG.to_vec();
    oversized.resize(5 * 1024 * 1024 + 1, 0);
    std::fs::write(temporary.path().join("large.png"), oversized)?;
    std::fs::write(
        temporary.path().join("not-an-image.png"),
        b"\0\xffnot PNG data",
    )?;
    repository::commit(
        &repository,
        repository::FEATURE,
        "binaries without previews",
    )?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    for path in ["large.png", "not-an-image.png"] {
        let file = version
            .files
            .iter()
            .find(|file| file.path == path)
            .ok_or("the binary did not arrive")?;
        assert!(file.binary);
        assert_eq!(file.base_png, b"");
        assert_eq!(file.head_png, b"");
    }
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn an_added_png_carries_its_head_image_without_text_or_base_image() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let repository = repository::review_repository(temporary.path())?;
    std::fs::write(temporary.path().join("image.png"), PNG)?;
    repository::commit(&repository, repository::FEATURE, "a PNG joins Head")?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    let file = version
        .files
        .iter()
        .find(|file| file.path == "image.png")
        .ok_or("the PNG did not arrive")?;
    assert!(file.binary);
    assert_eq!(file.head_png, PNG);
    assert_eq!(file.base_png, b"");
    assert_eq!(file.head_text, "");
    assert!(file.hunks.is_empty(), "the image has text hunks");
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
