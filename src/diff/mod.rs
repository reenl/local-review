mod context;
mod git;

use std::path::Path;

use crate::protocol::DiffFile;
use crate::protocol::DiffHunk;
use crate::protocol::DiffRow;
use crate::protocol::DiffVersion;
use crate::protocol::Side;

const CONTEXT_LINES: u32 = 3;

#[derive(Debug, thiserror::Error)]
pub enum DiffError {
    #[error("review found no commits in this repository; create a commit before reviewing")]
    NoCommits,
    #[error("review could not resolve Base; name it with review HEAD BASE or --base BASE")]
    NoBase,
    #[error("review could not read repository configuration: {reason}")]
    Configuration { reason: String },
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

pub struct ReviewPair {
    pub base: String,
    pub head: String,
    pub base_oid: String,
    pub head_oid: String,
    pub base_guess: Option<String>,
    pub detached: bool,
}

pub fn resolve_pair(
    directory: &Path,
    head: &str,
    base: Option<&str>,
) -> Result<ReviewPair, DiffError> {
    git::resolve_pair(directory, head, base)
}

pub fn diff_version(
    directory: &Path,
    pair: &ReviewPair,
    number: i32,
) -> Result<DiffVersion, DiffError> {
    let repository = git::open(directory)?;
    let base_oid = git::commit_of(&repository, &pair.base_oid)?;
    let head_oid = git::commit_of(&repository, &pair.head_oid)?;
    let merge_base = git::merge_base(&repository, base_oid, head_oid)?;
    let Some(merge_base_oid) = merge_base else {
        return Err(DiffError::NoMergeBase {
            base: pair.base.clone(),
            head: pair.head.clone(),
        });
    };
    let change = git::tree_diff(&repository, merge_base_oid, head_oid, CONTEXT_LINES)?;

    Ok(DiffVersion {
        number,
        base_oid: base_oid.to_string(),
        head_oid: head_oid.to_string(),
        merge_base_oid: merge_base_oid.to_string(),
        files: change.into_iter().map(diff_file).collect(),
        base_ref: pair.base.clone(),
        head_ref: pair.head.clone(),
        base_guess: pair.base_guess.clone(),
    })
}

fn diff_file(change: git::ChangedFile) -> DiffFile {
    let context_gaps = context::gaps(&change);
    DiffFile {
        context_gaps,
        base_no_newline: !change.base_text.is_empty() && !change.base_text.ends_with('\n'),
        head_no_newline: !change.head_text.is_empty() && !change.head_text.ends_with('\n'),
        path: change.path,
        old_path: change.renamed_from,
        hunks: change.hunks.into_iter().map(diff_hunk).collect(),
        base_text: change.base_text,
        head_text: change.head_text,
        binary: change.binary,
        base_mode: change.base_mode,
        head_mode: change.head_mode,
        base_blob_oid: change.base_blob_oid,
        head_blob_oid: change.head_blob_oid,
        base_png: change.base_png,
        head_png: change.head_png,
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

#[derive(Debug, thiserror::Error)]
pub enum PushError {
    #[error("push refused (repository is unavailable)")]
    RepositoryUnavailable,
    #[error("no remote configured")]
    NoRemote,
    #[error("push refused (origin is unreadable)")]
    UnreadableOrigin,
    #[error("push skipped (Head is not a local branch)")]
    HeadNotLocal,
    #[error("push refused (Head is unreadable)")]
    UnreadableHead,
    #[error("push skipped (Head changed since review)")]
    HeadChanged,
    #[error("push refused (origin URL is unreadable)")]
    UnreadableOriginUrl,
    #[error("push refused (origin push URL is unreadable)")]
    UnreadablePushUrl,
    #[error("push refused (origin push URL is invalid)")]
    InvalidPushUrl,
    #[error("push refused (non-fast-forward)")]
    NonFastForward,
    #[error("push refused ({reason})")]
    Refused { reason: String },
}

pub struct PushReport {
    pub status: String,
    pub compare_url: Option<String>,
}

pub fn head_branch(directory: &Path, reference: &str) -> Option<String> {
    let repository = git::open(directory).ok()?;
    git::branch_of(&repository, reference)
}

pub fn push_reviewed_head(directory: &Path, branch: Option<&str>, reviewed: &str) -> PushReport {
    match git::push_reviewed_head(directory, branch, reviewed) {
        Ok(report) => report,
        Err(error) => PushReport {
            status: error.to_string(),
            compare_url: None,
        },
    }
}
