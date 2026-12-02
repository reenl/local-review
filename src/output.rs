use std::io::Write;

pub trait OutputWriter {
    fn write_line(&mut self, line: &str);
}

#[derive(Default)]
pub struct StdoutWriter;

impl OutputWriter for StdoutWriter {
    fn write_line(&mut self, line: &str) {
        let _ = writeln!(std::io::stdout(), "{line}");
    }
}

#[derive(Default)]
pub struct RecordingWriter {
    lines: Vec<String>,
}

impl RecordingWriter {
    #[must_use = "the recorded lines are what a test asserts on"]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
}

impl OutputWriter for RecordingWriter {
    fn write_line(&mut self, line: &str) {
        self.lines.push(line.to_string());
    }
}
