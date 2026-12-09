use std::collections::BTreeMap;
use std::fmt::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

#[cfg(test)]
#[path = "../../tests/review_session/diff_versions_follow_the_reviewed_commits.rs"]
mod tests;

use crate::protocol::{
    GenericComment, Judgment, JudgmentKind, LineComment, ReviewClient, ReviewComments, Side,
    WriteLineComment,
};

use crate::diff::DiffError;
use crate::diff::ReviewPair;
use crate::diff::diff_version;
use crate::protocol::DiffVersion;

const FIRST_VERSION: i32 = 1;
pub const LIVENESS_PING_INTERVAL: Duration = Duration::from_secs(5);
pub const MISSED_PING_LIMIT: u32 = 3;

#[derive(Clone, Copy)]
pub enum VersionSelector {
    Latest,
    Number(i32),
}

impl VersionSelector {
    pub fn parse(text: &str) -> Option<Self> {
        if text == "latest" {
            return Some(Self::Latest);
        }
        text.parse::<i32>()
            .ok()
            .filter(|number| *number >= 1)
            .map(Self::Number)
    }
}

pub struct ReviewSession {
    latest: watch::Sender<i32>,
    directory: PathBuf,
    head_branch: Option<String>,
    pair: ReviewPair,
    address: SocketAddr,
    versions: Mutex<BTreeMap<i32, RecordedVersion>>,
    feedback: Mutex<Feedback>,
    shutdown: watch::Sender<bool>,
    clients: watch::Sender<ClientPresence>,
}

struct RecordedVersion {
    pair: ReviewPair,
    payload: Option<Arc<DiffVersion>>,
}

impl ReviewSession {
    pub fn start(
        directory: &Path,
        pair: ReviewPair,
        address: SocketAddr,
    ) -> Result<Self, DiffError> {
        let version = diff_version(directory, &pair, FIRST_VERSION)?;
        let mut versions = BTreeMap::new();
        versions.insert(
            FIRST_VERSION,
            RecordedVersion {
                pair: pair.clone(),
                payload: Some(Arc::new(version)),
            },
        );
        Ok(Self {
            latest: watch::channel(FIRST_VERSION).0,
            directory: directory.to_owned(),
            head_branch: crate::diff::head_branch(directory, &pair.head),
            pair,
            address,
            versions: Mutex::new(versions),
            feedback: Mutex::new(Feedback::default()),
            shutdown: watch::channel(false).0,
            clients: watch::channel(ClientPresence::default()).0,
        })
    }

    pub fn announcement(&self) -> String {
        format!("Reviewing {}...{}", self.pair.base, self.pair.head)
    }

    pub fn version_announcement(&self) -> String {
        let number = *self.latest.borrow();
        let version = self.version_pair(number);
        let merge_base = version
            .as_ref()
            .map_or("", |version| version.merge_base_oid.as_str());
        format!(
            "Diff version {}: Base {} ({}); Head {} ({}); merge base {}",
            number,
            self.pair.base,
            self.pair.base_oid,
            self.pair.head,
            self.pair.head_oid,
            merge_base
        )
    }

    pub fn resolution_notice(&self) -> Option<String> {
        self.pair
            .base_guess
            .as_ref()
            .map(|source| format!("Base guessed from {source}: {}", self.pair.base))
    }

    pub fn detached_head(&self) -> bool {
        self.pair.detached
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn review_origin(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn diff_version(&self, selector: VersionSelector) -> Option<Arc<DiffVersion>> {
        let mut versions = self.versions.lock().ok()?;
        let number = match selector {
            VersionSelector::Latest => *self.latest.borrow(),
            VersionSelector::Number(number) => number,
        };
        let version = versions.get_mut(&number)?;
        if version.payload.is_none() {
            version.payload = Some(Arc::new(
                diff_version(&self.directory, &version.pair, number).ok()?,
            ));
        }
        version.payload.clone()
    }

    fn version_pair(&self, number: i32) -> Option<ReviewPair> {
        self.versions
            .lock()
            .ok()?
            .get(&number)
            .map(|version| version.pair.clone())
    }

    fn cached_diff_version(&self, number: i32) -> Option<Arc<DiffVersion>> {
        self.versions.lock().ok()?.get(&number)?.payload.clone()
    }

    pub fn offers(&self) -> watch::Receiver<i32> {
        self.latest.subscribe()
    }

    pub async fn poll(&self) {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        loop {
            ticker.tick().await;
            let _ = self.offer_newer_version();
        }
    }

    fn offer_newer_version(&self) -> Result<(), DiffError> {
        let mut pair =
            crate::diff::resolve_pair(&self.directory, &self.pair.head, Some(&self.pair.base))?;
        pair.base_guess.clone_from(&self.pair.base_guess);
        let Ok(mut versions) = self.versions.lock() else {
            return Ok(());
        };
        let latest = *self.latest.borrow();
        let Some(current) = versions.get(&latest) else {
            return Ok(());
        };
        if pair.merge_base_oid == current.pair.merge_base_oid
            && pair.head_oid == current.pair.head_oid
        {
            return Ok(());
        }
        let Some(number) = latest.checked_add(1) else {
            return Ok(());
        };
        versions.insert(
            number,
            RecordedVersion {
                pair,
                payload: None,
            },
        );
        self.latest.send_replace(number);
        Ok(())
    }
}

#[derive(Default)]
struct ClientPresence {
    records: BTreeMap<String, ClientState>,
    next_id: u64,
    ever_connected: bool,
}

struct ClientState {
    accepted_version: i32,
    connections: usize,
}

impl ClientPresence {
    fn connected(&self) -> bool {
        self.records.values().any(|client| client.connections > 0)
    }
}

#[derive(Default)]
struct Feedback {
    line_comments: Vec<LineComment>,
    generic_comments: Vec<GenericComment>,
    outcome: Option<Outcome>,
    connected: bool,
    judged_version: Option<i32>,
}

#[derive(Clone, Copy)]
enum Outcome {
    Approve,
    FixReviewComments,
    Interrupted,
    Abandoned,
}

#[derive(Debug, thiserror::Error)]
pub enum FeedbackError {
    #[error("the Review session has already ended")]
    Ended,
    #[error(
        "the Line comment must name a displayed line, a Side, a Diff version and nonempty text"
    )]
    InvalidLineComment,
    #[error("write at least one Review comment before choosing Fix review comments")]
    NoReviewComments,
    #[error("a Generic comment needs nonempty text")]
    EmptyGenericComment,
    #[error("the Review session could not read its feedback")]
    Unavailable,
    #[error("choose Approve or Fix review comments to finish this Review session")]
    InvalidJudgment,
    #[error("the requested Diff version is not held by this Review session")]
    UnknownVersion,
    #[error("the Review client does not exist")]
    UnknownClient,
    #[error("the Review client cannot return to an earlier Diff version")]
    EarlierVersion,
    #[error("the requested Diff version does not exist")]
    InvalidDiffVersion,
}

pub struct Conclusion {
    pub markdown: String,
    pub exit_code: u8,
}

impl ReviewSession {
    pub fn write_line_comment(
        &self,
        request: WriteLineComment,
    ) -> Result<LineComment, FeedbackError> {
        let captured = self.capture_line_comment(request)?;
        let mut feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        if feedback.outcome.is_some() {
            return Err(FeedbackError::Ended);
        }
        feedback.line_comments.push(captured.clone());
        Ok(captured)
    }

    fn capture_line_comment(
        &self,
        request: WriteLineComment,
    ) -> Result<LineComment, FeedbackError> {
        let invalid = || FeedbackError::InvalidLineComment;
        let anchor = request.anchor.as_ref().ok_or_else(invalid)?;
        let version = self
            .cached_diff_version(request.diff_version)
            .ok_or_else(invalid)?;
        let file = version
            .files
            .iter()
            .find(|file| file.path == anchor.path)
            .ok_or_else(invalid)?;
        let (text, side) = match Side::try_from(anchor.side) {
            Ok(Side::Base) => (&file.base_text, Side::Base),
            Ok(Side::Head) => (&file.head_text, Side::Head),
            _ => return Err(invalid()),
        };
        if request.body.trim().is_empty()
            || anchor.start_line < 1
            || anchor.end_line < anchor.start_line
        {
            return Err(invalid());
        }
        let start = usize::try_from(anchor.start_line - 1).map_err(|_| invalid())?;
        let count =
            usize::try_from(anchor.end_line - anchor.start_line + 1).map_err(|_| invalid())?;
        let selected: Vec<&str> = text.split_inclusive('\n').skip(start).take(count).collect();
        if selected.len() != count
            || !(anchor.start_line..=anchor.end_line).all(|line| {
                file.hunks
                    .iter()
                    .flat_map(|hunk| &hunk.rows)
                    .chain(file.context_gaps.iter().flat_map(|gap| &gap.rows))
                    .any(|row| match side {
                        Side::Base => row.old_line == Some(line),
                        Side::Head => row.new_line == Some(line),
                        Side::Unspecified => false,
                    })
            })
        {
            return Err(invalid());
        }
        Ok(LineComment {
            diff_version: request.diff_version,
            anchor: request.anchor,
            body: request.body.trim().to_owned(),
            quoted_text: selected.concat(),
            display: None,
        })
    }

    pub fn write_generic_comment(
        &self,
        request: &GenericComment,
    ) -> Result<GenericComment, FeedbackError> {
        let body = request.body.trim();
        if body.is_empty() {
            return Err(FeedbackError::EmptyGenericComment);
        }
        let mut feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        if feedback.outcome.is_some() {
            return Err(FeedbackError::Ended);
        }
        let captured = GenericComment {
            body: body.to_owned(),
        };
        feedback.generic_comments.push(captured.clone());
        Ok(captured)
    }

    pub fn review_comments(&self) -> Result<ReviewComments, FeedbackError> {
        let feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        Ok(ReviewComments {
            line_comments: feedback.line_comments.clone(),
            generic_comments: feedback.generic_comments.clone(),
        })
    }

    pub fn review_comments_at(&self, number: i32) -> Result<ReviewComments, FeedbackError> {
        if self.cached_diff_version(number).is_none() {
            return Err(FeedbackError::InvalidDiffVersion);
        }
        let mut captured = self.review_comments()?;
        for item in &mut captured.line_comments {
            let current = self
                .capture_line_comment(WriteLineComment {
                    diff_version: number,
                    anchor: item.anchor.clone(),
                    body: item.body.clone(),
                })
                .ok();
            item.display = Some(crate::protocol::LineCommentDisplay {
                diff_version: number,
                anchor: current.as_ref().and_then(|current| current.anchor.clone()),
                outdated: current
                    .as_ref()
                    .is_none_or(|current| current.quoted_text != item.quoted_text),
            });
        }
        Ok(captured)
    }

    pub fn judge(&self, judgment: Judgment) -> Result<(), FeedbackError> {
        let outcome = match JudgmentKind::try_from(judgment.kind) {
            Ok(JudgmentKind::Approve) => Outcome::Approve,
            Ok(JudgmentKind::FixReviewComments) => Outcome::FixReviewComments,
            _ => return Err(FeedbackError::InvalidJudgment),
        };
        let mut feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        if feedback.outcome.is_some() {
            return Err(FeedbackError::Ended);
        }
        if matches!(outcome, Outcome::FixReviewComments)
            && feedback.line_comments.is_empty()
            && feedback.generic_comments.is_empty()
        {
            return Err(FeedbackError::NoReviewComments);
        }
        let number = judgment.diff_version.unwrap_or(FIRST_VERSION);
        if self.version_pair(number).is_none() {
            return Err(FeedbackError::InvalidJudgment);
        }
        feedback.judged_version = Some(number);
        feedback.outcome = Some(outcome);
        self.shutdown.send_replace(true);
        Ok(())
    }

    pub fn open_client(
        &self,
        accepted_version: Option<i32>,
    ) -> Result<ReviewClient, FeedbackError> {
        let accepted_version = accepted_version.unwrap_or(*self.latest.borrow());
        if self.version_pair(accepted_version).is_none() {
            return Err(FeedbackError::UnknownVersion);
        }
        let feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        if feedback.outcome.is_some() {
            return Err(FeedbackError::Ended);
        }
        let mut id = String::new();
        self.clients.send_modify(|presence| {
            presence.next_id += 1;
            id = presence.next_id.to_string();
            presence.records.insert(
                id.clone(),
                ClientState {
                    accepted_version,
                    connections: 0,
                },
            );
        });
        Ok(ReviewClient {
            id,
            accepted_version,
        })
    }

    pub fn accept_diff_version(
        &self,
        id: &str,
        number: i32,
    ) -> Result<ReviewClient, FeedbackError> {
        if self.version_pair(number).is_none() {
            return Err(FeedbackError::UnknownVersion);
        }
        let feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        if feedback.outcome.is_some() {
            return Err(FeedbackError::Ended);
        }
        let mut failure = FeedbackError::UnknownClient;
        let accepted = self.clients.send_if_modified(|presence| {
            let Some(client) = presence.records.get_mut(id) else {
                return false;
            };
            if number < client.accepted_version {
                failure = FeedbackError::EarlierVersion;
                return false;
            }
            client.accepted_version = number;
            true
        });
        if !accepted {
            return Err(failure);
        }
        Ok(ReviewClient {
            id: id.to_owned(),
            accepted_version: number,
        })
    }

    pub fn client_version(&self, id: &str) -> Option<i32> {
        self.clients
            .borrow()
            .records
            .get(id)
            .map(|client| client.accepted_version)
    }

    pub fn client_connected(&self, id: &str) {
        if let Ok(mut feedback) = self.feedback.lock() {
            feedback.connected = true;
        }
        self.clients.send_modify(|presence| {
            if let Some(client) = presence.records.get_mut(id) {
                client.connections += 1;
                presence.ever_connected = true;
            }
        });
    }

    pub fn client_disconnected(&self, id: &str, missed_pings: bool) {
        self.clients.send_modify(|presence| {
            if let Some(client) = presence.records.get_mut(id) {
                client.connections = client.connections.saturating_sub(1);
            }
        });
        if missed_pings && !self.clients.borrow().connected() {
            self.interrupt();
        }
    }

    pub async fn disconnected(&self) {
        let mut clients = self.clients.subscribe();
        let _ = clients.wait_for(|presence| presence.ever_connected).await;
        loop {
            let _ = clients.wait_for(|presence| !presence.connected()).await;
            if tokio::time::timeout(
                LIVENESS_PING_INTERVAL * MISSED_PING_LIMIT,
                clients.wait_for(ClientPresence::connected),
            )
            .await
            .is_err()
            {
                return;
            }
        }
    }

    pub fn interrupt(&self) {
        if let Ok(mut feedback) = self.feedback.lock()
            && feedback.outcome.is_none()
        {
            feedback.outcome = Some(
                if feedback.connected
                    || !feedback.line_comments.is_empty()
                    || !feedback.generic_comments.is_empty()
                {
                    Outcome::Interrupted
                } else {
                    Outcome::Abandoned
                },
            );
        }
        self.shutdown.send_replace(true);
    }

    pub async fn ended(&self) {
        let mut shutdown = self.shutdown.subscribe();
        let _ = shutdown.wait_for(|ended| *ended).await;
    }

    pub fn conclusion(&self) -> Result<Conclusion, FeedbackError> {
        let feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        let number = feedback.judged_version.unwrap_or(FIRST_VERSION);
        let version = self
            .version_pair(number)
            .ok_or(FeedbackError::Unavailable)?;
        let push = if matches!(feedback.outcome, Some(Outcome::Approve)) {
            Some(crate::diff::push_reviewed_head(
                &self.directory,
                self.head_branch.as_deref(),
                &version.head_oid,
            ))
        } else {
            None
        };
        let approved = push
            .as_ref()
            .map_or_else(String::new, |report| format!("Approve; {}", report.status));
        let (name, exit_code, instruction) = match feedback.outcome {
            Some(Outcome::Approve) => (
                approved.as_str(),
                0,
                "Head is accepted. Any Review comments below are follow-up work; they do not block this change.",
            ),
            Some(Outcome::FixReviewComments) => (
                "Fix review comments",
                10,
                "Revise Head to address the Review comments below.",
            ),
            Some(Outcome::Interrupted) => (
                "Interrupted",
                12,
                "Run `review` again before acting on these Review comments.",
            ),
            Some(Outcome::Abandoned) | None => ("Abandoned", 130, "No work is authorised."),
        };
        let mut counts = count_label(feedback.line_comments.len(), "Line comment");
        let generic_count = feedback.generic_comments.len();
        if generic_count > 0 {
            let _ = write!(
                counts,
                ", {}",
                count_label(generic_count, "Generic comment")
            );
        }
        let mut markdown = format!(
            "# {name}\n\n{instruction}\n\nBase: {} ({})\nHead: {} ({})\nMerge base: {}\nDiff version: {}\n\n{counts}\n",
            self.pair.base,
            version.base_oid,
            self.pair.head,
            version.head_oid,
            version.merge_base_oid,
            number
        );
        if generic_count > 0 {
            markdown.push_str("\n## Generic comments\n");
            for captured in &feedback.generic_comments {
                let _ = writeln!(markdown, "\n{}", captured.body);
            }
        }
        let mut grouped: BTreeMap<&str, Vec<&LineComment>> = BTreeMap::new();
        for captured in &feedback.line_comments {
            if let Some(anchor) = &captured.anchor {
                grouped.entry(&anchor.path).or_default().push(captured);
            }
        }
        for (path, captured) in grouped {
            let _ = writeln!(markdown, "\n## {}", inline_code(path));
            for captured in captured {
                if let Some(anchor) = &captured.anchor {
                    let side = if anchor.side == i32::from(Side::Base) {
                        "Base"
                    } else {
                        "Head"
                    };
                    let _ = writeln!(
                        markdown,
                        "\n### {side} lines {}–{} · Diff version {}\n",
                        anchor.start_line, anchor.end_line, captured.diff_version
                    );
                    for line in captured.quoted_text.lines() {
                        let _ = writeln!(markdown, "> {line}");
                    }
                    let _ = writeln!(markdown, "\n{}", captured.body);
                }
            }
        }
        if let Some(url) = push.and_then(|report| report.compare_url) {
            let _ = writeln!(markdown, "\n[Open the compare page]({url})");
        }
        Ok(Conclusion {
            markdown,
            exit_code,
        })
    }
}

fn inline_code(text: &str) -> String {
    let fence = "`".repeat(
        text.split(|character| character != '`')
            .map(str::len)
            .max()
            .unwrap_or_default()
            + 1,
    );
    format!("{fence} {text} {fence}")
}

fn count_label(count: usize, kind: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {kind}{plural}")
}
