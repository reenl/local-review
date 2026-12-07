use review::OutputWriter;
use review::RecordingErrorWriter;
use std::error::Error;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use std::sync::mpsc::channel;
use std::time::Duration;

const SESSION_TIMEOUT: Duration = Duration::from_secs(40);

struct ReviewOutput {
    lines: Vec<String>,
    opened: Sender<String>,
}

impl OutputWriter for ReviewOutput {
    fn write_line(&mut self, line: &str) {
        self.lines.push(line.to_owned());
        if let Some(origin) = line.strip_prefix("Review open at ") {
            let _ = self.opened.send(origin.to_owned());
        }
    }
}

pub struct CompletedReview {
    pub exit: ExitCode,
    pub lines: Vec<String>,
    pub errors: Vec<String>,
}

pub struct ReviewRun {
    pub origin: String,
    completed: Receiver<CompletedReview>,
    original: PathBuf,
}

impl ReviewRun {
    pub fn finish(&self) -> Result<CompletedReview, Box<dyn Error>> {
        Ok(self.completed.recv_timeout(SESSION_TIMEOUT)?)
    }
}

impl Drop for ReviewRun {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.original);
    }
}

pub fn start(directory: &Path) -> Result<ReviewRun, Box<dyn Error>> {
    let original = std::env::current_dir()?;
    std::env::set_current_dir(directory)?;
    let (opened, receiver) = channel();
    let (completed, completion) = channel();
    std::thread::spawn(move || {
        let mut output = ReviewOutput {
            lines: Vec::new(),
            opened,
        };
        let mut errors = RecordingErrorWriter::default();
        let exit = review::run(
            &[
                "feature".to_owned(),
                "main".to_owned(),
                "--no-open".to_owned(),
            ],
            &mut output,
            &mut errors,
        );
        let _ = completed.send(CompletedReview {
            exit,
            lines: output.lines,
            errors: errors.lines().to_vec(),
        });
    });
    let mut running = ReviewRun {
        origin: String::new(),
        completed: completion,
        original,
    };
    running.origin = receiver.recv_timeout(SESSION_TIMEOUT)?;
    Ok(running)
}
