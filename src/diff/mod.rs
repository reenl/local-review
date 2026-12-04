mod git;

use std::path::Path;

use crate::protocol::DiffFile;
use crate::protocol::DiffHunk;
use crate::protocol::DiffRow;
use crate::protocol::DiffVersion;
use crate::protocol::Side;

#[derive(Debug, thiserror::Error)]
pub enum DiffError {
    #[error("review found no git repository in {directory}")]
    NoRepository { directory: String },
    #[error("review found no {reference} in this repository")]
    UnknownRef { reference: String },
    #[error("review cannot review {reference}: {reason}")]
    UnreadableRef { reference: String, reason: String },
    #[error("review found no merge base between {base} and {head}")]
    NoMergeBase { base: String, head: String },
    #[error("review could not compute the Diff version: {reason}")]
    DiffFailed { reason: String },
    #[error("review could not read a file in the Diff version: {reason}")]
    UnreadableFile { reason: String },
}

pub fn diff_version(
    directory: &Path,
    base: &str,
    head: &str,
    number: i32,
) -> Result<DiffVersion, DiffError> {
    let repository = git::open(directory)?;
    let base_oid = git::commit_of(&repository, base)?;
    let head_oid = git::commit_of(&repository, head)?;
    let merge_base_oid = git::merge_base(&repository, base_oid, head_oid)?;
    let change = git::change(&repository, merge_base_oid, head_oid)?;

    Ok(DiffVersion {
        number,
        base_oid: base_oid.to_string(),
        head_oid: head_oid.to_string(),
        merge_base_oid: merge_base_oid.to_string(),
        files: change.into_iter().map(diff_file).collect(),
    })
}

fn diff_file(change: git::PatchFile) -> DiffFile {
    let renamed = change.base_path != change.head_path;
    DiffFile {
        path: change.head_path,
        old_path: renamed.then_some(change.base_path),
        hunks: change.hunks.into_iter().map(diff_hunk).collect(),
        base_text: change.base_text,
        head_text: change.head_text,
    }
}

fn diff_hunk(hunk: git::PatchHunk) -> DiffHunk {
    DiffHunk {
        old_start: hunk.base_start,
        new_start: hunk.head_start,
        rows: hunk.rows.into_iter().map(diff_row).collect(),
    }
}

fn diff_row(row: git::PatchRow) -> DiffRow {
    DiffRow {
        old_line: row.base_line,
        new_line: row.head_line,
        side: side_of(row.kind) as i32,
        text: row.text,
    }
}

fn side_of(kind: git::RowKind) -> Side {
    match kind {
        git::RowKind::Removed => Side::Base,
        git::RowKind::Context | git::RowKind::Added => Side::Head,
    }
}
