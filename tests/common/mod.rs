#![allow(dead_code)]

use std::io::BufRead;
use std::io::BufReader;
use std::os::unix::fs::PermissionsExt;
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

pub struct ReviewProcess {
    pub lines: Receiver<String>,
    pub origin: String,
    pub startup: Vec<String>,
    child: Child,
}

impl ReviewProcess {
    pub fn next_line(&self, timeout: Duration) -> Option<String> {
        self.lines.recv_timeout(timeout).ok()
    }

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

pub fn start(args: &[&str], cwd: &Path) -> Result<ReviewProcess, Box<dyn std::error::Error>> {
    start_with_path(args, cwd, None)
}

pub fn start_with_path(
    args: &[&str],
    cwd: &Path,
    path: Option<&str>,
) -> Result<ReviewProcess, Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_review"));
    command
        .args(args)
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
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    let mut startup: Vec<String> = Vec::new();
    let mut url = None;
    while url.is_none() && Instant::now() < deadline {
        match receiver.recv_timeout(STARTUP_TIMEOUT) {
            Ok(line) => match line.strip_prefix(URL_PREFIX) {
                Some(rest) => url = Some(rest.to_owned()),
                None => startup.push(line),
            },
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    let Some(url) = url else {
        return Err(format!("review never printed a line starting with {URL_PREFIX}").into());
    };
    Ok(ReviewProcess {
        lines: receiver,
        origin: url,
        startup,
        child,
    })
}

pub fn socket_url(origin: &str) -> String {
    origin.replace("http://", "ws://") + "/api/ws"
}

pub fn path_with_launcher(dir: &Path, script: &str) -> Result<String, Box<dyn std::error::Error>> {
    let launcher = dir.join("xdg-open");
    std::fs::write(&launcher, script)?;
    std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755))?;
    let system = std::env::var("PATH").unwrap_or_default();
    Ok(format!("{}:{system}", dir.display()))
}

pub fn path_with_fake_xdg_open(
    dir: &Path,
    marker: &Path,
) -> Result<String, Box<dyn std::error::Error>> {
    let script = format!("#!/bin/sh\necho \"$1\" >> '{}'\n", marker.display());
    path_with_launcher(dir, &script)
}
