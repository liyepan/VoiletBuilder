use anyhow::{Context, Result};
use parking_lot::Mutex;
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use regex::Regex;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;

const MAX_LINES: usize = 2000;

pub struct PtyTerminal {
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    _master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    pub buffer: Arc<Mutex<String>>,
    pub revision: Arc<AtomicU64>,
}

impl PtyTerminal {
    pub fn spawn(cwd: &Path) -> Result<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 120,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("打开 PTY 失败")?;

        let shell = if cfg!(windows) {
            std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string())
        } else {
            std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
        };

        let mut cmd = CommandBuilder::new(shell);
        if cwd.is_dir() {
            cmd.cwd(cwd);
        }
        if !cfg!(windows) {
            cmd.env("TERM", "dumb");
        }

        let _child = pair.slave.spawn_command(cmd).context("启动终端 Shell 失败")?;
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().context("克隆 PTY reader 失败")?;
        let writer = pair.master.take_writer().context("获取 PTY writer 失败")?;

        let buffer = Arc::new(Mutex::new(String::new()));
        let revision = Arc::new(AtomicU64::new(0));
        let buf_clone = buffer.clone();
        let rev_clone = revision.clone();

        thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&chunk[..n]);
                        let cleaned = strip_ansi(&text);
                        let mut buf = buf_clone.lock();
                        buf.push_str(&cleaned);
                        let line_count = buf.lines().count();
                        if line_count > MAX_LINES {
                            let drop_lines = line_count - MAX_LINES;
                            if let Some((idx, _)) = buf.match_indices('\n').nth(drop_lines) {
                                buf.drain(..=idx);
                            }
                        }
                        rev_clone.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        });

        Ok(Self {
            writer: Arc::new(Mutex::new(writer)),
            _master: Arc::new(Mutex::new(pair.master)),
            buffer,
            revision,
        })
    }

    pub fn write_line(&self, line: &str) -> Result<()> {
        let mut w = self.writer.lock();
        write!(w, "{line}\r\n")?;
        w.flush()?;
        Ok(())
    }

    pub fn send_ctrl_c(&self) -> Result<()> {
        let mut w = self.writer.lock();
        w.write_all(&[0x03])?;
        w.flush()?;
        Ok(())
    }

    pub fn clear(&self) {
        self.buffer.lock().clear();
        self.revision.fetch_add(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> String {
        self.buffer.lock().clone()
    }
}

pub fn strip_ansi(input: &str) -> String {
    static ANSI_RE: OnceLock<Regex> = OnceLock::new();
    let re = ANSI_RE.get_or_init(|| {
        Regex::new(r"\x1B(?:\[[0-9;?]*[ -/]*[@-~]|\][^\x07\x1B]*(?:\x07|\x1B\\)|[@-Z\\-_])")
            .expect("valid ansi regex")
    });
    re.replace_all(input, "").replace('\r', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_ansi() {
        let raw = "\x1b[32mOK\x1b[0m\r\nhello";
        assert_eq!(strip_ansi(raw), "OK\nhello");
    }
}
