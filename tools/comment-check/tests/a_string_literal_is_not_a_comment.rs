use comment_check::check;

#[test]
fn a_comment_inside_a_string_literal_is_not_a_comment() {
    let text = "const REVIEW: &str = \"https://github.com/reenl/local-review/compare\";\n";
    assert_eq!(check("links.rs", text), 0);
}

#[test]
fn a_nested_block_comment_marker_is_one_comment() {
    assert_eq!(
        check("planning.rs", "/* outer /* inner */ still banned */\n"),
        1
    );
}
