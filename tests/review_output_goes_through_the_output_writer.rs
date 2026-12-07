use review::RecordingErrorWriter;
use review::RecordingWriter;
use review::run;
use std::process::ExitCode;

const USAGE: &str = "usage: review [HEAD [BASE]] [--head HEAD] [--base BASE] [--no-open]";

#[test]
fn review_writes_through_the_output_writers_it_is_given() {
    let mut output = RecordingWriter::default();
    let mut errors = RecordingErrorWriter::default();
    let status = run(&["--no-such-flag".to_owned()], &mut output, &mut errors);
    assert_eq!(status, ExitCode::FAILURE);
    assert_eq!(output.lines().len(), 0);
    assert_eq!(errors.lines().len(), 2);
    assert_eq!(
        errors.lines().first().map(String::as_str),
        Some("review does not understand --no-such-flag")
    );
    assert_eq!(errors.lines().get(1).map(String::as_str), Some(USAGE));
}

#[test]
fn review_refuses_more_arguments_than_a_head_and_a_base() {
    let mut output = RecordingWriter::default();
    let mut errors = RecordingErrorWriter::default();
    let status = run(
        &["v2".to_owned(), "v1".to_owned(), "v0".to_owned()],
        &mut output,
        &mut errors,
    );
    assert_eq!(status, ExitCode::FAILURE);
    assert_eq!(output.lines().len(), 0);
    assert_eq!(
        errors.lines().first().map(String::as_str),
        Some("review takes at most two arguments: HEAD then BASE")
    );
    assert_eq!(errors.lines().get(1).map(String::as_str), Some(USAGE));
}
