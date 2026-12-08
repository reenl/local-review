use super::{Feedback, FeedbackError, ReviewSession};
use crate::protocol::{ReviewReply, ReviewThread, ReviewThreadResolution, WriteReviewReply};

impl Feedback {
    pub(super) fn new_thread(&mut self) -> Result<ReviewThread, FeedbackError> {
        self.last_thread_id = self
            .last_thread_id
            .checked_add(1)
            .ok_or(FeedbackError::Unavailable)?;
        Ok(ReviewThread {
            id: self.last_thread_id,
            author: "User".to_owned(),
            replies: Vec::new(),
            resolved: false,
        })
    }

    fn thread_mut(&mut self, id: i32) -> Option<&mut ReviewThread> {
        self.line_comments
            .iter_mut()
            .filter_map(|item| item.thread.as_mut())
            .chain(
                self.generic_comments
                    .iter_mut()
                    .filter_map(|item| item.thread.as_mut()),
            )
            .find(|thread| thread.id == id)
    }

    pub(super) fn has_unresolved_threads(&self) -> bool {
        self.line_comments
            .iter()
            .map(|item| item.thread.as_ref())
            .chain(
                self.generic_comments
                    .iter()
                    .map(|item| item.thread.as_ref()),
            )
            .any(|thread| !thread.is_some_and(|thread| thread.resolved))
    }
}

impl ReviewSession {
    pub fn write_review_reply(
        &self,
        id: i32,
        request: &WriteReviewReply,
    ) -> Result<ReviewThread, FeedbackError> {
        let body = request.body.trim();
        if body.is_empty() {
            return Err(FeedbackError::EmptyReviewReply);
        }
        let mut feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        if feedback.outcome.is_some() {
            return Err(FeedbackError::Ended);
        }
        let thread = feedback
            .thread_mut(id)
            .ok_or(FeedbackError::UnknownThread)?;
        if thread.resolved {
            return Err(FeedbackError::ResolvedThread);
        }
        thread.replies.push(ReviewReply {
            author: "User".to_owned(),
            body: body.to_owned(),
        });
        Ok(thread.clone())
    }

    pub fn resolve_review_thread(
        &self,
        id: i32,
        request: ReviewThreadResolution,
    ) -> Result<ReviewThread, FeedbackError> {
        let mut feedback = self
            .feedback
            .lock()
            .map_err(|_| FeedbackError::Unavailable)?;
        if feedback.outcome.is_some() {
            return Err(FeedbackError::Ended);
        }
        let thread = feedback
            .thread_mut(id)
            .ok_or(FeedbackError::UnknownThread)?;
        thread.resolved = request.resolved;
        Ok(thread.clone())
    }
}
