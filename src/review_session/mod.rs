use std::collections::BTreeMap;
use std::fmt::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::watch;

use crate::protocol::{
    Judgment, JudgmentKind, LineComment, ReviewComments, Side, WriteLineComment,
};

use crate::diff::DiffError;
use crate::diff::diff_version;
use crate::protocol::DiffVersion;
use crate::protocol::DiffVersionOffer;

const FIRST_VERSION: i32 = 1;

pub struct ReviewPair {
    pub base: String,
    pub head: String,
}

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
    latest: i32,
    pair: ReviewPair,
    address: SocketAddr,
    versions: BTreeMap<i32, DiffVersion>,
    feedback: Mutex<Feedback>,
    shutdown: watch::Sender<bool>,
    clients: watch::Sender<ClientPresence>,
}

impl ReviewSession {
    pub fn start(
        directory: &Path,
        pair: ReviewPair,
        address: SocketAddr,
    ) -> Result<Self, DiffError> {
        let version = diff_version(directory, &pair.base, &pair.head, FIRST_VERSION)?;
        let mut versions = BTreeMap::new();
        versions.insert(FIRST_VERSION, version);
        Ok(Self {
            latest: FIRST_VERSION,
            pair,
            address,
            versions,
            feedback: Mutex::new(Feedback::default()),
            shutdown: watch::channel(false).0,
            clients: watch::channel(ClientPresence::default()).0,
        })
    }

    pub fn announcement(&self) -> String {
        format!("Reviewing {}...{}", self.pair.base, self.pair.head)
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn review_origin(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn offer_of_latest(&self) -> DiffVersionOffer {
        DiffVersionOffer {
            number: self.latest,
        }
    }

    pub fn diff_version(&self, selector: VersionSelector) -> Option<&DiffVersion> {
        match selector {
            VersionSelector::Latest => self.versions.get(&self.latest),
            VersionSelector::Number(number) => self.versions.get(&number),
        }
    }
}

#[derive(Default)]
struct ClientPresence {
    count: usize,
    ever_connected: bool,
}

#[derive(Default)]
struct Feedback {
    line_comments: Vec<LineComment>,
    outcome: Option<Outcome>,
    connected: bool,
}

#[derive(Clone, Copy)]
enum Outcome {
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
    #[error("write at least one Line comment before choosing Fix review comments")]
    NoReviewComments,
    #[error("the Review session could not read its feedback")]
    Unavailable,
    #[error("choose Fix review comments to finish this Review session")]
    InvalidJudgment,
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
            .versions
            .get(&request.diff_version)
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
        })
    }

    pub fn review_comments(&self) -> Result<ReviewComments, FeedbackError> {
        let feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        Ok(ReviewComments {
            line_comments: feedback.line_comments.clone(),
        })
    }

    pub fn judge(&self, judgment: Judgment) -> Result<(), FeedbackError> {
        if judgment.kind != i32::from(JudgmentKind::FixReviewComments) {
            return Err(FeedbackError::InvalidJudgment);
        }
        let mut feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        if feedback.outcome.is_some() {
            return Err(FeedbackError::Ended);
        }
        if feedback.line_comments.is_empty() {
            return Err(FeedbackError::NoReviewComments);
        }
        feedback.outcome = Some(Outcome::FixReviewComments);
        self.shutdown.send_replace(true);
        Ok(())
    }

    pub fn client_connected(&self) {
        if let Ok(mut feedback) = self.feedback.lock() {
            feedback.connected = true;
        }
        self.clients.send_modify(|presence| {
            presence.count += 1;
            presence.ever_connected = true;
        });
    }

    pub fn client_disconnected(&self) {
        self.clients
            .send_modify(|presence| presence.count = presence.count.saturating_sub(1));
    }

    pub async fn disconnected(&self) {
        let mut clients = self.clients.subscribe();
        let _ = clients.wait_for(|presence| presence.ever_connected).await;
        loop {
            let _ = clients.wait_for(|presence| presence.count == 0).await;
            if tokio::time::timeout(
                Duration::from_secs(30),
                clients.wait_for(|presence| presence.count > 0),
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
                if feedback.connected || !feedback.line_comments.is_empty() {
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
        let (name, exit_code, instruction) = match feedback.outcome {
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
        let version = self
            .versions
            .get(&self.latest)
            .ok_or(FeedbackError::Unavailable)?;
        let count = feedback.line_comments.len();
        let kind = if count == 1 {
            "Line comment"
        } else {
            "Line comments"
        };
        let mut markdown = format!(
            "# {name}\n\n{instruction}\n\nBase: {} ({})\nHead: {} ({})\nMerge base: {}\n\n{count} {kind}\n",
            self.pair.base,
            version.base_oid,
            self.pair.head,
            version.head_oid,
            version.merge_base_oid
        );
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
