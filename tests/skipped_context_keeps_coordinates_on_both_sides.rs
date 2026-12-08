#[path = "common/diff_version.rs"]
mod diff_version;
#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/response.rs"]
mod response;

use prost::Message;
use review::{Anchor, LineComment, Side, WriteLineComment};
use std::collections::BTreeSet;
use std::error::Error;

#[test]
fn skipped_context_keeps_coordinates_before_between_and_after_hunks() -> Result<(), Box<dyn Error>>
{
    let temporary = tempfile::tempdir()?;
    let repo = repository::review_repository(temporary.path())?;
    repository::switch(&repo, "main")?;
    let source: Vec<String> = (1..=120).map(|line| format!("line {line}")).collect();
    repository::write_file(temporary.path(), repository::PLAN_PATH, &source.join("\n"))?;
    let base = repository::commit(&repo, "main", "a long file with no final newline")?;
    repository::branch_at(&repo, "context", base)?;
    repository::switch(&repo, "context")?;
    let changed = source
        .iter()
        .enumerate()
        .flat_map(|(index, line)| match index {
            49 => vec!["changed fifty".to_owned(), "an inserted line".to_owned()],
            99 => vec!["changed one hundred".to_owned()],
            _ => vec![line.clone()],
        })
        .collect::<Vec<_>>();
    repository::write_file(temporary.path(), repository::PLAN_PATH, &changed.join("\n"))?;
    repository::commit(&repo, "context", "two separate changes")?;
    let (mut review, _) =
        harness::start(&["context", "main", "--no-open"], temporary.path(), None)?;
    let version = diff_version::fetch_diff_version(&review.origin, "latest")?;
    let file = version.files.first().ok_or("no file in Diff version")?;
    assert_eq!(file.hunks.len(), 2);
    assert_eq!(
        file.context_gaps
            .iter()
            .map(|gap| gap.before_hunk)
            .collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    let all = file
        .hunks
        .iter()
        .flat_map(|hunk| &hunk.rows)
        .chain(file.context_gaps.iter().flat_map(|gap| &gap.rows));
    let mut base_lines = BTreeSet::new();
    let mut head_lines = BTreeSet::new();
    for row in all {
        if let Some(line) = row.old_line {
            base_lines.insert(line);
            let index = usize::try_from(line - 1)?;
            assert_eq!(source.get(index), Some(&row.text));
        }
        if let Some(line) = row.new_line {
            head_lines.insert(line);
            let index = usize::try_from(line - 1)?;
            assert_eq!(changed.get(index), Some(&row.text));
        }
    }
    assert_eq!(base_lines, (1..=120).collect());
    assert_eq!(head_lines, (1..=121).collect());
    let anchor = Anchor {
        path: repository::PLAN_PATH.to_owned(),
        side: Side::Base.into(),
        start_line: 1,
        end_line: 1,
    };
    let response = reqwest::blocking::Client::new()
        .post(format!("{}/api/review-comment", review.origin))
        .header("content-type", "application/x-protobuf")
        .body(
            WriteLineComment {
                diff_version: 1,
                anchor: Some(anchor.clone()),
                body: "A Line comment on expanded context".to_owned(),
            }
            .encode_to_vec(),
        )
        .send()?;
    assert_eq!(response.status().as_u16(), 200);
    let captured = LineComment::decode(response.bytes()?)?;
    assert_eq!(captured.anchor, Some(anchor));
    assert_eq!(captured.quoted_text, "line 1\n");
    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(12));
    Ok(())
}
