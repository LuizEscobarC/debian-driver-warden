use std::cell::RefCell;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use application::ports::ProgressLog;

const OWNER_ONLY: u32 = 0o600;

#[derive(Debug, Default)]
pub struct ConsoleFileLog {
    file: Option<RefCell<File>>,
    path: Option<PathBuf>,
}

impl ConsoleFileLog {
    pub fn console() -> Self {
        Self::default()
    }

    pub fn with_file(directory: &Path, stamp: &str) -> std::io::Result<Self> {
        fs::create_dir_all(directory)?;
        let path = directory.join(format!("update-{stamp}.log"));
        let file = OpenOptions::new().create(true).append(true).mode(OWNER_ONLY).open(&path)?;
        Ok(Self { file: Some(RefCell::new(file)), path: Some(path) })
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn write(&self, console: &str, plain: &str) {
        println!("{console}");
        if let Some(file) = &self.file {
            let _ = writeln!(file.borrow_mut(), "{plain}");
        }
    }
}

impl ProgressLog for ConsoleFileLog {
    fn step(&self, text: &str) {
        self.write(&format!("\n\x1b[1;34m==> {text}\x1b[0m"), &format!("\n==> {text}"));
    }

    fn note(&self, text: &str) {
        self.write(&format!("    {text}"), &format!("    {text}"));
    }

    fn alert(&self, text: &str) {
        self.write(&format!("\x1b[1;33m[!] {text}\x1b[0m"), &format!("[!] {text}"));
    }
}
