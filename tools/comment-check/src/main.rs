use comment_check::SUMMARY;
use comment_check::check;
use comment_check::rust_paths;
use std::io::Write;

fn main() {
    let mut found = 0;
    for path in rust_paths() {
        let Ok(text) = std::fs::read_to_string(&path) else {
            writeln!(std::io::stderr(), "comment-check: cannot read {path}").unwrap_or_default();
            std::process::exit(1);
        };
        found += check(&path, &text);
    }
    if found > 0 {
        writeln!(std::io::stdout(), "{found} {SUMMARY}").unwrap_or_default();
        std::process::exit(1);
    }
}
