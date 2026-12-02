use review::RecordingWriter;
use review::run;

#[test]
fn review_writes_through_the_output_writer_it_is_given() {
    let mut writer = RecordingWriter::default();
    run(&[], &mut writer);
    assert_eq!(writer.lines(), vec!["hello world".to_string()]);
}
