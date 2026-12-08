use std::io::BufRead;
use std::io::BufReader;
use std::path::Path;
use std::process::Child;
use std::process::Command;
use std::process::ExitStatus;
use std::process::Stdio;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::channel;
use std::thread::spawn;
use std::time::Duration;
use std::time::Instant;

const URL_PREFIX: &str = "Review open at ";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
const LINE_TIMEOUT: Duration = Duration::from_secs(5);

pub struct ReviewProcess {
    pub origin: String,
    child: Child,
}

impl ReviewProcess {
    pub fn interrupt(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let pid = i32::try_from(self.child.id()).map_err(|_| "the child pid does not fit")?;
        if unsafe { libc::kill(pid, libc::SIGINT) } != 0 {
            return Err("sending SIGINT to the Review session failed"
                .to_owned()
                .into());
        }
        Ok(())
    }

    pub fn wait(&mut self) -> Result<ExitStatus, Box<dyn std::error::Error>> {
        Ok(self.child.wait()?)
    }
}

impl Drop for ReviewProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn start(
    args: &[&str],
    cwd: &Path,
    path: Option<&str>,
) -> Result<(ReviewProcess, Vec<String>), Box<dyn std::error::Error>> {
    start_with_environment(args, cwd, path, &[])
}

pub fn start_with_environment(
    args: &[&str],
    cwd: &Path,
    path: Option<&str>,
    environment: &[(&str, &str)],
) -> Result<(ReviewProcess, Vec<String>), Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_review"));
    command
        .args(args)
        .envs(environment.iter().copied())
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let mut child = command.spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or("review produced no stdout to read")?;
    let (sender, receiver) = channel();
    spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let (origin, startup) = read_announcement(&receiver)?;
    Ok((ReviewProcess { origin, child }, startup))
}

fn read_announcement(
    receiver: &Receiver<String>,
) -> Result<(String, Vec<String>), Box<dyn std::error::Error>> {
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    let mut startup: Vec<String> = Vec::new();
    while Instant::now() < deadline {
        match receiver.recv_timeout(LINE_TIMEOUT) {
            Ok(line) => match line.strip_prefix(URL_PREFIX) {
                Some(rest) => return Ok((rest.to_owned(), startup)),
                None => startup.push(line),
            },
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    Err(format!("review never printed a line starting with {URL_PREFIX}").into())
}
