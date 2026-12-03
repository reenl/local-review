use comment_check::check;

#[test]
fn a_line_comment_in_rust_is_reported() {
    assert_eq!(
        check("planning.rs", "fn main() {\n    // a justification\n}\n"),
        1
    );
}

#[test]
fn a_block_comment_and_an_unterminated_one_are_reported() {
    assert_eq!(
        check(
            "planning.rs",
            "/* a justification */\nfn main() {}\n/* open\n"
        ),
        2
    );
}
