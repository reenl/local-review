use review::RecordingErrorWriter;
use review::RecordingWriter;
use review::run;
use std::process::ExitCode;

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
}

#[test]
fn review_names_its_arguments_when_asked_for_help() {
    let mut output = RecordingWriter::default();
    let mut errors = RecordingErrorWriter::default();
    let status = run(&["--help".to_owned()], &mut output, &mut errors);
    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(errors.lines().len(), 0);
    assert_eq!(
        output.lines().first().map(String::as_str),
        Some("usage: review [HEAD [BASE]] [--head HEAD] [--base BASE] [--no-open]")
    );
}
