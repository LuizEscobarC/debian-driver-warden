use std::env;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const SYSTEM_PATHS: &str = "/usr/sbin:/sbin";

#[derive(Debug, Clone, Copy, Default)]
pub struct Process;

#[derive(Debug, Clone)]
pub struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Process {
    fn command(program: &str, args: &[&str]) -> Command {
        let path = env::var("PATH").unwrap_or_default();
        let mut command = Command::new(program);
        command
            .args(args)
            .env("LC_ALL", "C.UTF-8")
            .env("PATH", format!("{path}:{SYSTEM_PATHS}"))
            .env("DEBIAN_FRONTEND", "noninteractive")
            .stdin(Stdio::null());
        command
    }

    pub fn run(&self, program: &str, args: &[&str]) -> Option<Output> {
        let output = Self::command(program, args).output().ok()?;
        Some(Output {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    pub fn run_in(&self, directory: &Path, program: &str, args: &[&str]) -> Option<Output> {
        let output = Self::command(program, args).current_dir(directory).output().ok()?;
        Some(Output {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    pub fn text(&self, program: &str, args: &[&str]) -> String {
        self.run(program, args).map(|o| o.stdout.trim().to_owned()).unwrap_or_default()
    }

    pub fn lines(&self, program: &str, args: &[&str]) -> Vec<String> {
        self.text(program, args)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_owned)
            .collect()
    }

    pub fn succeeds(&self, program: &str, args: &[&str]) -> bool {
        self.run(program, args).is_some_and(|o| o.success)
    }

    pub fn is_installed(&self, program: &str) -> bool {
        let path = env::var("PATH").unwrap_or_default();
        format!("{path}:{SYSTEM_PATHS}")
            .split(':')
            .any(|directory| Path::new(directory).join(program).is_file())
    }

    pub fn run_with_input(&self, program: &str, args: &[&str], input: &str) -> Result<(), String> {
        let mut child = Self::command(program, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        child
            .stdin
            .take()
            .ok_or("stdin unavailable")?
            .write_all(input.as_bytes())
            .map_err(|e| e.to_string())?;
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
        }
    }

    pub fn stream(&self, program: &str, args: &[&str], sink: &dyn Fn(&str)) -> Result<(), String> {
        let mut child = Self::command(program, args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{program}: {e}"))?;
        if let Some(stdout) = child.stdout.take() {
            BufReader::new(stdout).lines().map_while(Result::ok).for_each(|line| sink(&line));
        }
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        String::from_utf8_lossy(&output.stderr).lines().for_each(sink);
        if output.status.success() {
            Ok(())
        } else {
            Err(format!("{program} exited with {}", output.status))
        }
    }
}
