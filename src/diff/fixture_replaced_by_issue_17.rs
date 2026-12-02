use crate::protocol::DiffFile;
use crate::protocol::DiffHunk;
use crate::protocol::DiffRow;
use crate::protocol::DiffVersion;
use crate::protocol::Side;

const FIXTURE_BASE_OID: &str = "fixture-base-oid";
const FIXTURE_HEAD_OID: &str = "fixture-head-oid";
const FIXTURE_MERGE_BASE_OID: &str = "fixture-merge-base-oid";

const PLANNING_BASE_TEXT: &str = "# Planning\n- write the diff slice\n- review it\n";
const PLANNING_HEAD_TEXT: &str =
    "# Planning\n- write the diff slice and the fixture\n- review it\n";
const MESSAGE_BASE_TEXT: &str = "";
const MESSAGE_HEAD_TEXT: &str = "pub fn message() -> String {\n    String::new()\n}\n";

pub fn two_file_fixture(number: i32) -> DiffVersion {
    DiffVersion {
        number,
        base_oid: FIXTURE_BASE_OID.to_owned(),
        head_oid: FIXTURE_HEAD_OID.to_owned(),
        merge_base_oid: FIXTURE_MERGE_BASE_OID.to_owned(),
        files: vec![planning_file(), message_file()],
    }
}

fn planning_file() -> DiffFile {
    DiffFile {
        path: "notes/planning.md".to_owned(),
        hunks: vec![DiffHunk {
            old_start: 1,
            new_start: 1,
            rows: vec![
                line(Some(1), Some(1), Side::Head, "# Planning"),
                line(Some(2), None, Side::Base, "- write the diff slice"),
                line(
                    None,
                    Some(2),
                    Side::Head,
                    "- write the diff slice and the fixture",
                ),
                line(Some(3), Some(3), Side::Head, "- review it"),
            ],
        }],
        base_text: PLANNING_BASE_TEXT.to_owned(),
        head_text: PLANNING_HEAD_TEXT.to_owned(),
    }
}

fn message_file() -> DiffFile {
    DiffFile {
        path: "src/message.rs".to_owned(),
        hunks: vec![DiffHunk {
            old_start: 0,
            new_start: 1,
            rows: vec![
                line(None, Some(1), Side::Head, "pub fn message() -> String {"),
                line(None, Some(2), Side::Head, "    String::new()"),
                line(None, Some(3), Side::Head, "}"),
            ],
        }],
        base_text: MESSAGE_BASE_TEXT.to_owned(),
        head_text: MESSAGE_HEAD_TEXT.to_owned(),
    }
}

fn line(old_line: Option<i32>, new_line: Option<i32>, side: Side, text: &str) -> DiffRow {
    DiffRow {
        old_line,
        new_line,
        side: side as i32,
        text: text.to_owned(),
    }
}
