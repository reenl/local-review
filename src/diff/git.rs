use std::cell::RefCell;
use std::path::Path;

use git2::Delta;
use git2::DiffDelta;
use git2::DiffFindOptions;
use git2::DiffLine;
use git2::DiffOptions;
use git2::ErrorCode;
use git2::ObjectType;
use git2::Oid;
use git2::Repository;

use crate::diff::{DiffError, PushError, PushReport, ReviewPair};

const RENAME_THRESHOLD: u16 = 50;
const RENAME_LIMIT: usize = 200;
const MAX_PNG_BYTES: usize = 5 * 1024 * 1024;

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

struct PatchFile {
    path: String,
    renamed_from: Option<String>,
    base_oid: Oid,
    head_oid: Oid,
    hunks: Vec<PatchHunk>,
    binary: bool,
    base_mode: u32,
    head_mode: u32,
}

pub struct ChangedFile {
    pub path: String,
    pub renamed_from: Option<String>,
    pub base_text: String,
    pub head_text: String,
    pub hunks: Vec<PatchHunk>,
    pub binary: bool,
    pub base_mode: u32,
    pub head_mode: u32,
    pub base_blob_oid: String,
    pub head_blob_oid: String,
    pub base_png: Vec<u8>,
    pub head_png: Vec<u8>,
}

pub fn open(directory: &Path) -> Result<Repository, DiffError> {
    Repository::open_ext(
        directory,
        git2::RepositoryOpenFlags::FROM_ENV,
        &[] as &[&Path],
    )
    .map_err(|_| DiffError::NoRepository {
        directory: directory.display().to_string(),
    })
}

pub fn resolve_pair(
    directory: &Path,
    head: &str,
    base: Option<&str>,
) -> Result<ReviewPair, DiffError> {
    let repository = open(directory)?;
    if repository.is_empty().map_err(|error| diff_failed(&error))? {
        return Err(DiffError::NoCommits);
    }
    let head_oid = commit_of(&repository, head)?;
    let detached = head == "HEAD"
        && repository
            .head_detached()
            .map_err(|error| diff_failed(&error))?;
    let head = if head == "HEAD" && !detached {
        repository
            .head()
            .ok()
            .and_then(|reference| reference.shorthand().ok().map(str::to_owned))
            .unwrap_or_else(|| head.to_owned())
    } else {
        head.to_owned()
    };
    let (base, base_oid, base_guess) = match base {
        Some(base) => (base.to_owned(), commit_of(&repository, base)?, None),
        None => default_base(&repository)?,
    };
    let merge_base_oid =
        merge_base(&repository, base_oid, head_oid)?.ok_or_else(|| DiffError::NoMergeBase {
            base: base.clone(),
            head: head.clone(),
        })?;
    Ok(ReviewPair {
        base,
        head,
        base_oid: base_oid.to_string(),
        head_oid: head_oid.to_string(),
        merge_base_oid: merge_base_oid.to_string(),
        base_guess,
        detached,
    })
}

fn default_base(repository: &Repository) -> Result<(String, Oid, Option<String>), DiffError> {
    if let Ok(reference) = repository.find_reference("refs/remotes/origin/HEAD")
        && reference.symbolic_target().ok().flatten().is_some()
        && let Ok(resolved) = reference.resolve()
        && let Ok(commit) = resolved.peel_to_commit()
        && let Ok(name) = resolved.shorthand()
    {
        return Ok((
            name.to_owned(),
            commit.id(),
            Some("refs/remotes/origin/HEAD".to_owned()),
        ));
    }
    let configuration = repository
        .config()
        .map_err(|error| DiffError::Configuration {
            reason: error.message().to_owned(),
        })?;
    let configured = match configuration.get_string("init.defaultBranch") {
        Ok(name) => Some(name),
        Err(error) if error.code() == ErrorCode::NotFound => None,
        Err(error) => {
            return Err(DiffError::Configuration {
                reason: error.message().to_owned(),
            });
        }
    };
    let candidates = configured
        .iter()
        .map(|name| (name.as_str(), "init.defaultBranch"))
        .chain([("main", "main fallback"), ("master", "master fallback")]);
    for (name, source) in candidates {
        if let Ok(reference) = repository.find_reference(&format!("refs/heads/{name}"))
            && let Ok(commit) = reference.peel_to_commit()
        {
            return Ok((name.to_owned(), commit.id(), Some(source.to_owned())));
        }
    }
    Err(DiffError::NoBase)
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

pub fn merge_base(repository: &Repository, base: Oid, head: Oid) -> Result<Option<Oid>, DiffError> {
    match repository.merge_base(base, head) {
        Ok(oid) => Ok(Some(oid)),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
        Err(error) => Err(diff_failed(&error)),
    }
}

pub fn tree_diff(
    repository: &Repository,
    base: Oid,
    head: Oid,
    context_lines: u32,
) -> Result<Vec<ChangedFile>, DiffError> {
    let base_tree = tree_of(repository, base)?;
    let head_tree = tree_of(repository, head)?;
    let mut options = DiffOptions::new();
    options.context_lines(context_lines);
    let mut similarity = DiffFindOptions::new();
    similarity
        .renames(true)
        .rename_threshold(RENAME_THRESHOLD)
        .rename_limit(RENAME_LIMIT);

    let mut patch = repository
        .diff_tree_to_tree(Some(&base_tree), Some(&head_tree), Some(&mut options))
        .map_err(|error| diff_failed(&error))?;
    patch
        .find_similar(Some(&mut similarity))
        .map_err(|error| diff_failed(&error))?;

    let files: RefCell<Vec<PatchFile>> = RefCell::new(Vec::new());
    patch
        .foreach(
            &mut |delta, _similarity| match patch_file(&delta) {
                Some(file) => {
                    files.borrow_mut().push(file);
                    true
                }
                None => false,
            },
            Some(&mut |_delta, _binary| {
                if let Some(file) = files.borrow_mut().last_mut() {
                    file.binary = true;
                }
                true
            }),
            Some(&mut |_delta, hunk| {
                let mut recorded = files.borrow_mut();
                if let Some(file) = recorded.last_mut() {
                    file.hunks.push(PatchHunk {
                        base_start: line_number(hunk.old_start()),
                        head_start: line_number(hunk.new_start()),
                        rows: Vec::new(),
                    });
                }
                true
            }),
            Some(&mut |_delta, _hunk, line| {
                let mut recorded = files.borrow_mut();
                let current_hunk = recorded.last_mut().and_then(|file| file.hunks.last_mut());
                if let (Some(hunk), Some(row)) = (current_hunk, row_of(&line)) {
                    hunk.rows.push(row);
                }
                true
            }),
        )
        .map_err(|error| diff_failed(&error))?;

    files
        .into_inner()
        .into_iter()
        .map(|file| {
            Ok(ChangedFile {
                path: file.path,
                renamed_from: file.renamed_from,
                base_text: if file.binary {
                    String::new()
                } else {
                    blob_text(repository, file.base_oid)?
                },
                head_text: if file.binary {
                    String::new()
                } else {
                    blob_text(repository, file.head_oid)?
                },
                hunks: file.hunks,
                binary: file.binary,
                base_mode: file.base_mode,
                head_mode: file.head_mode,
                base_blob_oid: file.base_oid.to_string(),
                head_blob_oid: file.head_oid.to_string(),
                base_png: png_bytes(repository, file.base_oid)?,
                head_png: png_bytes(repository, file.head_oid)?,
            })
        })
        .collect()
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

fn patch_file(delta: &DiffDelta<'_>) -> Option<PatchFile> {
    let path = delta
        .new_file()
        .path()
        .or_else(|| delta.old_file().path())?;
    let renamed_from = match delta.status() {
        Delta::Renamed => delta
            .old_file()
            .path()
            .map(|former| former.to_string_lossy().into_owned()),
        _carries_no_rename => None,
    };
    Some(PatchFile {
        path: path.to_string_lossy().into_owned(),
        renamed_from,
        base_oid: delta.old_file().id(),
        head_oid: delta.new_file().id(),
        hunks: Vec::new(),
        binary: false,
        base_mode: delta.old_file().mode().into(),
        head_mode: delta.new_file().mode().into(),
    })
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

fn png_bytes(repository: &Repository, oid: Oid) -> Result<Vec<u8>, DiffError> {
    if oid.is_zero() {
        return Ok(Vec::new());
    }
    let blob = repository
        .find_blob(oid)
        .map_err(|error| DiffError::UnreadableFile {
            reason: error.message().to_owned(),
        })?;
    let content = blob.content();
    if content.len() <= MAX_PNG_BYTES && content.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok(content.to_vec())
    } else {
        Ok(Vec::new())
    }
}

fn diff_failed(error: &git2::Error) -> DiffError {
    DiffError::DiffFailed {
        reason: error.message().to_owned(),
    }
}

pub fn branch_of(repository: &Repository, reference: &str) -> Option<String> {
    let (_, reference) = repository.revparse_ext(reference).ok()?;
    let reference = reference?.resolve().ok()?;
    if !reference.is_branch() {
        return None;
    }
    Some(reference.name().ok()?.to_owned())
}

pub fn push_reviewed_head(
    directory: &Path,
    branch: Option<&str>,
    reviewed: &str,
) -> Result<PushReport, PushError> {
    let repository = open(directory).map_err(|_| PushError::RepositoryUnavailable)?;
    let origin = repository.find_remote("origin").map_err(|error| {
        if error.code() == ErrorCode::NotFound {
            PushError::NoRemote
        } else {
            PushError::UnreadableOrigin
        }
    })?;
    let branch = branch.ok_or(PushError::HeadNotLocal)?;
    let reviewed = Oid::from_str(reviewed).map_err(|_| PushError::UnreadableHead)?;
    if repository
        .find_reference(branch)
        .ok()
        .and_then(|reference| reference.target())
        != Some(reviewed)
    {
        return Err(PushError::HeadChanged);
    }
    let primary_url = origin.url().map_err(|_| PushError::UnreadableOriginUrl)?;
    let push_url = origin
        .pushurl()
        .map_err(|_| PushError::UnreadablePushUrl)?
        .unwrap_or(primary_url);
    let mut destination = repository
        .remote_anonymous(push_url)
        .map_err(|_| PushError::InvalidPushUrl)?;
    let mut rejected = None;
    let result = {
        let mut callbacks = git2::RemoteCallbacks::new();
        let mut attempts = 0;
        callbacks.credentials(|url, username, allowed| {
            attempts += 1;
            if attempts > 3 {
                return Err(git2::Error::from_str("authentication refused"));
            }
            if allowed.contains(git2::CredentialType::SSH_KEY) {
                git2::Cred::ssh_key_from_agent(username.unwrap_or("git"))
            } else if allowed.contains(git2::CredentialType::USERNAME) {
                git2::Cred::username(username.unwrap_or("git"))
            } else {
                git2::Cred::credential_helper(&repository.config()?, url, username)
                    .or_else(|_| git2::Cred::default())
            }
        });
        callbacks.push_negotiation(|updates| {
            if updates
                .iter()
                .any(|update| update.dst() != reviewed || update.dst_refname().ok() != Some(branch))
            {
                return Err(git2::Error::from_str("Head changed since review"));
            }
            Ok(())
        });
        callbacks.push_update_reference(|_, status| {
            if let Some(status) = status {
                rejected = Some(status.to_owned());
            }
            Ok(())
        });
        let mut options = git2::PushOptions::new();
        options.remote_callbacks(callbacks);
        destination.push(&[format!("{branch}:{branch}")], Some(&mut options))
    };
    result.map_err(|error| {
        if error.code() == ErrorCode::NotFastForward {
            PushError::NonFastForward
        } else {
            PushError::Refused {
                reason: error
                    .message()
                    .lines()
                    .next()
                    .unwrap_or("unknown error")
                    .to_owned(),
            }
        }
    })?;
    if let Some(reason) = rejected {
        return Err(PushError::Refused { reason });
    }
    let compare_url = origin.url().ok().and_then(|url| compare_url(url, branch));
    Ok(PushReport {
        status: "branch pushed to origin".to_owned(),
        compare_url,
    })
}

fn compare_url(remote: &str, branch: &str) -> Option<String> {
    let project = remote
        .strip_prefix("git@github.com:")
        .or_else(|| remote.strip_prefix("https://github.com/"))
        .or_else(|| remote.strip_prefix("ssh://git@github.com/"))?;
    let project = project
        .trim_end_matches('/')
        .strip_suffix(".git")
        .unwrap_or(project.trim_end_matches('/'));
    if project.split('/').count() != 2 || project.split('/').any(str::is_empty) {
        return None;
    }
    let branch = branch.strip_prefix("refs/heads/")?;
    let encoded = branch.bytes().fold(String::new(), |mut output, byte| {
        use std::fmt::Write;
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            output.push(char::from(byte));
        } else {
            let _ = write!(output, "%{byte:02X}");
        }
        output
    });
    Some(format!(
        "https://github.com/{project}/compare/{encoded}?expand=1"
    ))
}
