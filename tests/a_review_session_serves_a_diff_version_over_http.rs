#[path = "common/review.rs"]
mod harness;
#[path = "common/response.rs"]
mod response;

use prost::Message;
use review::DiffFile;
use review::DiffVersion;
use review::Side;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn a_review_session_serves_a_diff_version_over_http() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let (mut review, _startup) = harness::start(&["--no-open"], temporary.path(), None)?;

    let response = reqwest::blocking::Client::new()
        .get(format!("{}/api/diff-version/latest", review.origin))
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    let content_type = response::content_type(&response);
    let version = DiffVersion::decode(response.bytes()?)?;

    assert_eq!(content_type, "application/x-protobuf");
    assert_eq!(version.number, 1);
    assert_eq!(version.files.len(), 2);

    let rows_of = |file: &DiffFile| -> Vec<(Option<i32>, Option<i32>, Side)> {
        file.hunks
            .iter()
            .flat_map(|hunk| {
                hunk.rows
                    .iter()
                    .map(|row| (row.old_line, row.new_line, row.side()))
            })
            .collect()
    };

    let planning = version
        .files
        .first()
        .ok_or("the Diff version carried no files")?;
    assert_eq!(planning.path, "notes/planning.md");
    assert_eq!(
        rows_of(planning),
        vec![
            (Some(1), Some(1), Side::Head),
            (Some(2), None, Side::Base),
            (None, Some(2), Side::Head),
            (Some(3), Some(3), Side::Head),
        ]
    );
    assert_eq!(
        planning.base_text,
        "# Planning\n- write the diff slice\n- review it\n"
    );
    assert_eq!(
        planning.head_text,
        "# Planning\n- write the diff slice and the fixture\n- review it\n"
    );

    let message = version
        .files
        .get(1)
        .ok_or("the Diff version carried one file")?;
    assert_eq!(message.path, "src/message.rs");
    assert_eq!(
        rows_of(message),
        vec![
            (None, Some(1), Side::Head),
            (None, Some(2), Side::Head),
            (None, Some(3), Side::Head),
        ]
    );
    assert_eq!(message.base_text, "");
    assert_eq!(
        message.head_text,
        "pub fn message() -> String {\n    String::new()\n}\n"
    );

    review.interrupt()?;
    let status = review.wait()?;
    assert!(status.success(), "exit {:?}", status.code());
    Ok(())
}
