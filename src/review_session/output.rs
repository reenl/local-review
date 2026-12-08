use std::collections::BTreeMap;
use std::fmt::Write;

use super::{Feedback, inline_code};
use crate::protocol::{LineComment, ReviewThread, Side};

pub(super) fn write_review_comments(markdown: &mut String, feedback: &Feedback) {
    write_threads(markdown, feedback, false);
    if feedback
        .line_comments
        .iter()
        .any(|item| resolved(item.thread.as_ref()))
        || feedback
            .generic_comments
            .iter()
            .any(|item| resolved(item.thread.as_ref()))
    {
        markdown.push_str(
            "\n## Resolved threads\n\nResolved history; no work is requested for these threads.\n",
        );
        write_threads(markdown, feedback, true);
    }
}

fn resolved(thread: Option<&ReviewThread>) -> bool {
    thread.is_some_and(|thread| thread.resolved)
}

fn write_threads(markdown: &mut String, feedback: &Feedback, history: bool) {
    let heading = if history { "###" } else { "##" };
    let generic: Vec<_> = feedback
        .generic_comments
        .iter()
        .filter(|item| resolved(item.thread.as_ref()) == history)
        .collect();
    if !generic.is_empty() {
        let _ = writeln!(markdown, "\n{heading} Generic comments");
        for item in generic {
            write_messages(markdown, &item.body, item.thread.as_ref());
        }
    }
    let mut grouped: BTreeMap<&str, Vec<&LineComment>> = BTreeMap::new();
    for captured in &feedback.line_comments {
        if resolved(captured.thread.as_ref()) == history
            && let Some(anchor) = &captured.anchor
        {
            grouped.entry(&anchor.path).or_default().push(captured);
        }
    }
    for (path, captured) in grouped {
        let _ = writeln!(markdown, "\n{heading} {}", inline_code(path));
        for item in captured {
            if let Some(anchor) = &item.anchor {
                let side = if anchor.side == i32::from(Side::Base) {
                    "Base"
                } else {
                    "Head"
                };
                let _ = writeln!(
                    markdown,
                    "\n{heading}# {side} lines {}–{} · Diff version {}\n",
                    anchor.start_line, anchor.end_line, item.diff_version
                );
                for line in item.quoted_text.lines() {
                    let _ = writeln!(markdown, "> {line}");
                }
                write_messages(markdown, &item.body, item.thread.as_ref());
            }
        }
    }
}

fn write_messages(markdown: &mut String, body: &str, thread: Option<&ReviewThread>) {
    let author = thread.map_or("User", |thread| thread.author.as_str());
    let _ = writeln!(markdown, "\n**{author}**\n\n{body}");
    if let Some(thread) = thread {
        for reply in &thread.replies {
            let _ = writeln!(markdown, "\n**{}** (Reply)\n\n{}", reply.author, reply.body);
        }
    }
}
