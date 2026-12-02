use rustc_lexer::{TokenKind, tokenize};
use std::io::Write;
use std::process::Command;

fn report(path: &str, text: &str, offset: usize, kind: &str) {
    let prefix = &text[..offset];
    let line = prefix.matches('\n').count() + 1;
    let col = offset - prefix.rfind('\n').map_or(0, |i| i + 1) + 1;
    writeln!(std::io::stdout(), "{path}:{line}:{col}: {kind}").unwrap_or_default();
}

fn check(path: &str, text: &str) -> usize {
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

const TEMPLATE_COMMENT: &str = "<!--";

fn check_template(path: &str, text: &str) -> usize {
    let mut found = 0;
    for (offset, _) in text.match_indices(TEMPLATE_COMMENT) {
        report(path, text, offset, "template comment");
        found += 1;
    }
    found
}

const GIT_PATHS: [&str; 5] = [
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
];

fn judged_paths(suffix: &str) -> Vec<String> {
    let Ok(output) = Command::new("git").args(GIT_PATHS).output() else {
        writeln!(std::io::stderr(), "comment-check: git ls-files failed").unwrap_or_default();
        std::process::exit(1);
    };
    String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| path.ends_with(suffix))
        .map(String::from)
        .collect()
}

fn main() {
    let mut found = 0;
    for path in judged_paths(".rs") {
        let Ok(text) = std::fs::read_to_string(&path) else {
            writeln!(std::io::stderr(), "comment-check: cannot read {path}").unwrap_or_default();
            std::process::exit(1);
        };
        found += check(&path, &text);
    }
    let templates = judged_paths(".vue")
        .into_iter()
        .chain(judged_paths(".html"))
        .filter(|path| !path.starts_with("frontend/src/gen/"));
    for path in templates {
        let Ok(text) = std::fs::read_to_string(&path) else {
            writeln!(std::io::stderr(), "comment-check: cannot read {path}").unwrap_or_default();
            std::process::exit(1);
        };
        found += check_template(&path, &text);
    }
    if found > 0 {
        writeln!(
            std::io::stdout(),
            "{found} source comment(s): ADR-0010 bans them, docs/standards.md says what to do instead"
        )
        .unwrap_or_default();
        std::process::exit(1);
    }
}
