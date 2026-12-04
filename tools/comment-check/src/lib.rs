use rustc_lexer::{TokenKind, tokenize};
use std::io::Write;
use std::process::Command;

const GIT_PATHS: [&str; 5] = [
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
];
const RUST_SUFFIX: &str = ".rs";

pub const SUMMARY: &str =
    "source comment(s) found: ADR-0010 bans them, docs/standards.md says what to do instead";

#[must_use]
pub fn rust_paths() -> Vec<String> {
    let Ok(output) = Command::new("git").args(GIT_PATHS).output() else {
        writeln!(std::io::stderr(), "comment-check: git ls-files failed").unwrap_or_default();
        std::process::exit(1);
    };
    String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| path.ends_with(RUST_SUFFIX))
        .map(String::from)
        .collect()
}

fn report(path: &str, text: &str, offset: usize, kind: &str) {
    let prefix = &text[..offset];
    let line = prefix.matches('\n').count() + 1;
    let col = offset - prefix.rfind('\n').map_or(0, |i| i + 1) + 1;
    writeln!(std::io::stdout(), "{path}:{line}:{col}: {kind}").unwrap_or_default();
}

#[must_use]
pub fn check(path: &str, text: &str) -> usize {
    let mut offset = 0;
    let mut found = 0;
    for token in tokenize(text) {
        match token.kind {
            TokenKind::LineComment => {
                report(path, text, offset, "line comment");
                found += 1;
            }
            TokenKind::BlockComment { terminated } => {
                let kind = if terminated {
                    "block comment"
                } else {
                    "unterminated block comment"
                };
                report(path, text, offset, kind);
                found += 1;
            }
            _ => {}
        }
        offset += token.len;
    }
    found
}
