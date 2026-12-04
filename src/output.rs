use std::io::Write;

pub trait OutputWriter {
    fn write_line(&mut self, line: &str);
}

pub trait ErrorWriter {
    fn write_error_line(&mut self, line: &str);
}

#[derive(Default)]
pub struct StdoutWriter;

impl OutputWriter for StdoutWriter {
    fn write_line(&mut self, line: &str) {
        let _ = writeln!(std::io::stdout(), "{line}");
    }
}

#[derive(Default)]
pub struct StderrWriter;

impl ErrorWriter for StderrWriter {
    fn write_error_line(&mut self, line: &str) {
        let _ = writeln!(std::io::stderr(), "{line}");
    }
}

#[derive(Default)]
pub struct RecordingWriter {
    lines: Vec<String>,
}

#[derive(Default)]
pub struct RecordingErrorWriter {
    lines: Vec<String>,
}

impl RecordingWriter {
    #[must_use = "the recorded lines are what a test asserts on"]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
}

impl RecordingErrorWriter {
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

impl ErrorWriter for RecordingErrorWriter {
    fn write_error_line(&mut self, line: &str) {
        self.lines.push(line.to_string());
    }
}
