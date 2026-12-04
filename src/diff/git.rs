use std::collections::BTreeMap;
use std::path::Path;

use git2::DiffDelta;
use git2::DiffFindOptions;
use git2::DiffLine;
use git2::DiffOptions;
use git2::ErrorCode;
use git2::ObjectType;
use git2::Oid;
use git2::Repository;

use crate::diff::DiffError;

const CONTEXT_LINES: u32 = 3;
type HunkCoords = (u32, u32, u32, u32);
type FilePair = (String, String);

#[derive(Clone, Copy)]
pub enum RowKind {
    Context,
    Removed,
    Added,
}

pub struct PatchRow {
    pub kind: RowKind,
    pub base_line: Option<i32>,
    pub head_line: Option<i32>,
    pub text: String,
}

pub struct PatchHunk {
    pub base_start: i32,
    pub head_start: i32,
    pub rows: Vec<PatchRow>,
}

pub struct PatchFile {
    pub base_path: String,
    pub head_path: String,
    pub base_text: String,
    pub head_text: String,
    pub hunks: Vec<PatchHunk>,
}

pub fn open(directory: &Path) -> Result<Repository, DiffError> {
    Repository::discover(directory).map_err(|_| DiffError::NoRepository {
        directory: directory.display().to_string(),
    })
}

pub fn commit_of(repository: &Repository, reference: &str) -> Result<Oid, DiffError> {
    let target = repository
        .revparse_single(reference)
        .map_err(|error| match error.code() {
            ErrorCode::NotFound => DiffError::UnknownRef {
                reference: reference.to_owned(),
            },
            _code => DiffError::UnreadableRef {
                reference: reference.to_owned(),
                reason: error.message().to_owned(),
            },
        })?;
    let commit = target
        .peel(ObjectType::Commit)
        .map_err(|_| DiffError::UnreadableRef {
            reference: reference.to_owned(),
            reason: "it is not a commit".to_owned(),
        })?;
    Ok(commit.id())
}

pub fn merge_base(repository: &Repository, base: Oid, head: Oid) -> Result<Oid, DiffError> {
    match repository.merge_base(base, head) {
        Ok(oid) => Ok(oid),
        Err(error) if error.code() == ErrorCode::NotFound => Err(DiffError::NoMergeBase {
            base: base.to_string(),
            head: head.to_string(),
        }),
        Err(error) => Err(diff_failed(&error)),
    }
}

pub fn change(
    repository: &Repository,
    merge_base: Oid,
    head: Oid,
) -> Result<Vec<PatchFile>, DiffError> {
    let base_tree = tree_of(repository, merge_base)?;
    let head_tree = tree_of(repository, head)?;
    let mut options = DiffOptions::new();
    options.context_lines(CONTEXT_LINES);
    let mut similarity = DiffFindOptions::new();
    similarity.renames(true);

    let mut patch = repository
        .diff_tree_to_tree(Some(&base_tree), Some(&head_tree), Some(&mut options))
        .map_err(|error| diff_failed(&error))?;
    patch
        .find_similar(Some(&mut similarity))
        .map_err(|error| diff_failed(&error))?;

    let mut marks: BTreeMap<FilePair, Vec<HunkCoords>> = BTreeMap::new();
    let mut rows: BTreeMap<(FilePair, HunkCoords), Vec<PatchRow>> = BTreeMap::new();
    patch
        .foreach(
            &mut |_delta, _similarity| true,
            None,
            Some(&mut |delta, hunk| {
                if let Some(pair) = paths_of(&delta) {
                    marks.entry(pair).or_default().push(coords_of(&hunk));
                }
                true
            }),
            Some(&mut |delta, hunk, line| {
                let (Some(hunk), Some(row), Some(pair)) = (hunk, row_of(&line), paths_of(&delta))
                else {
                    return true;
                };
                rows.entry((pair, coords_of(&hunk))).or_default().push(row);
                true
            }),
        )
        .map_err(|error| diff_failed(&error))?;

    let mut files: Vec<PatchFile> = Vec::new();
    for delta in patch.deltas() {
        let Some(pair) = paths_of(&delta) else {
            continue;
        };
        let mut hunks: Vec<PatchHunk> = Vec::new();
        for coords in marks.remove(&pair).unwrap_or_default() {
            let hunk_rows = rows.remove(&(pair.clone(), coords)).unwrap_or_default();
            if hunk_rows.is_empty() {
                continue;
            }
            hunks.push(PatchHunk {
                base_start: line_number(coords.0),
                head_start: line_number(coords.2),
                rows: hunk_rows,
            });
        }
        let (base_path, head_path) = pair;
        files.push(PatchFile {
            base_text: blob_text(repository, delta.old_file().id())?,
            head_text: blob_text(repository, delta.new_file().id())?,
            base_path,
            head_path,
            hunks,
        });
    }
    Ok(files)
}

fn tree_of(repository: &Repository, commit: Oid) -> Result<git2::Tree<'_>, DiffError> {
    let commit = repository
        .find_commit(commit)
        .map_err(|_| DiffError::UnreadableRef {
            reference: commit.to_string(),
            reason: "it is not a commit".to_owned(),
        })?;
    commit.tree().map_err(|error| diff_failed(&error))
}

fn coords_of(hunk: &git2::DiffHunk<'_>) -> HunkCoords {
    (
        hunk.old_start(),
        hunk.old_lines(),
        hunk.new_start(),
        hunk.new_lines(),
    )
}

fn paths_of(delta: &DiffDelta<'_>) -> Option<FilePair> {
    let head_path = delta
        .new_file()
        .path()
        .or_else(|| delta.old_file().path())?;
    let base_path = delta.old_file().path().unwrap_or(head_path);
    Some((
        base_path.to_string_lossy().into_owned(),
        head_path.to_string_lossy().into_owned(),
    ))
}

fn row_of(line: &DiffLine<'_>) -> Option<PatchRow> {
    let (kind, on_base_side, on_head_side) = match line.origin() {
        '-' => (RowKind::Removed, true, false),
        ' ' => (RowKind::Context, true, true),
        '+' => (RowKind::Added, false, true),
        _carries_no_row => return None,
    };
    let base_line = if on_base_side {
        coordinate(line, true)
    } else {
        None
    };
    let head_line = if on_head_side {
        coordinate(line, false)
    } else {
        None
    };
    Some(PatchRow {
        kind,
        base_line,
        head_line,
        text: row_text(line.content()),
    })
}

fn coordinate(line: &DiffLine<'_>, base_side: bool) -> Option<i32> {
    let number = if base_side {
        line.old_lineno()
    } else {
        line.new_lineno()
    };
    number
        .filter(|number| *number > 0)
        .and_then(|number| i32::try_from(number).ok())
}

fn row_text(content: &[u8]) -> String {
    let without_newline = content.strip_suffix(b"\n").unwrap_or(content);
    String::from_utf8_lossy(without_newline).into_owned()
}

fn line_number(start: u32) -> i32 {
    i32::try_from(start).unwrap_or(i32::MAX)
}

fn blob_text(repository: &Repository, oid: Oid) -> Result<String, DiffError> {
    if oid.is_zero() {
        return Ok(String::new());
    }
    let blob = repository
        .find_blob(oid)
        .map_err(|error| DiffError::UnreadableFile {
            reason: error.message().to_owned(),
        })?;
    Ok(String::from_utf8_lossy(blob.content()).into_owned())
}

fn diff_failed(error: &git2::Error) -> DiffError {
    DiffError::DiffFailed {
        reason: error.message().to_owned(),
    }
}
