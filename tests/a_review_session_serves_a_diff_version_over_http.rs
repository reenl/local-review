mod common;

use prost::Message;
use review::DiffVersion;
use review::Side;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

fn row(
    old_line: Option<i32>,
    new_line: Option<i32>,
    side: Side,
) -> (Option<i32>, Option<i32>, Side) {
    (old_line, new_line, side)
}

#[test]
fn a_review_session_serves_a_diff_version_over_http() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let mut review = common::start(&["--no-open"], temporary.path())?;

    let response = reqwest::blocking::Client::new()
        .get(format!("{}/api/diff-version/latest", review.origin))
        .send()?;
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let status = response.status().as_u16();
    let body = response.bytes()?;
    let version = DiffVersion::decode(body)?;

    assert_eq!(status, 200);
    assert_eq!(content_type, "application/x-protobuf");
    assert_eq!(version.number, 1);
    assert_eq!(version.files.len(), 2);

    let notes = version
        .files
        .first()
        .ok_or("the Diff version carried no files")?;
    assert_eq!(notes.path, "notes/planning.md");
    let notes_rows: Vec<(Option<i32>, Option<i32>, Side)> = notes
        .hunks
        .iter()
        .flat_map(|hunk| {
            hunk.rows
                .iter()
                .map(|r| row(r.old_line, r.new_line, r.side()))
        })
        .collect();
    assert_eq!(
        notes_rows,
        vec![
            row(Some(1), Some(1), Side::Head),
            row(Some(2), None, Side::Base),
            row(None, Some(2), Side::Head),
            row(Some(3), Some(3), Side::Head),
        ]
    );
    assert_eq!(
        notes.base_text,
        "# Planning\n- write the diff slice\n- review it\n"
    );
    assert_eq!(
        notes.head_text,
        "# Planning\n- write the diff slice and the fixture\n- review it\n"
    );

    let message = version
        .files
        .get(1)
        .ok_or("the Diff version carried one file")?;
    assert_eq!(message.path, "src/message.rs");
    let message_rows: Vec<(Option<i32>, Option<i32>, Side)> = message
        .hunks
        .iter()
        .flat_map(|hunk| {
            hunk.rows
                .iter()
                .map(|r| row(r.old_line, r.new_line, r.side()))
        })
        .collect();
    assert_eq!(
        message_rows,
        vec![
            row(None, Some(1), Side::Head),
            row(None, Some(2), Side::Head),
            row(None, Some(3), Side::Head),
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
