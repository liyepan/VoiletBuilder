use anyhow::{Context, Result};
use parking_lot::Mutex;
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

/// A real pseudo-terminal (ConPTY on Windows) running the user's shell.
pub struct PtyTerminal {
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    killer: Arc<Mutex<Box<dyn ChildKiller + Send + Sync>>>,
    output: Mutex<Option<Receiver<Vec<u8>>>>,
}

impl PtyTerminal {
    pub fn spawn(cwd: &Path, cols: u16, rows: u16) -> Result<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(2),
                cols: cols.max(10),
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("打开 PTY 失败")?;

        let shell = if cfg!(windows) {
            std::env::var("COMSPEC")
                .ok()
                .filter(|s| !s.trim().is_empty() && Path::new(s).is_file())
                .unwrap_or_else(|| "cmd.exe".to_string())
        } else {
            std::env::var("SHELL")
                .ok()
                .filter(|s| Path::new(s).is_file())
                .unwrap_or_else(|| {
                    if Path::new("/bin/bash").is_file() {
                        "/bin/bash".to_string()
                    } else {
                        "/bin/sh".to_string()
                    }
                })
        };

        let mut cmd = CommandBuilder::new(shell);
        if cwd.is_dir() {
            cmd.cwd(cwd);
        }
        if !cfg!(windows) {
            cmd.env("TERM", "xterm-256color");
            cmd.env("COLORTERM", "truecolor");
        }

        let child = pair.slave.spawn_command(cmd).context("启动终端 Shell 失败")?;
        let killer = child.clone_killer();
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().context("克隆 PTY reader 失败")?;
        let writer = pair.master.take_writer().context("获取 PTY writer 失败")?;
        let (tx, rx) = mpsc::channel::<Vec<u8>>();

        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if tx.send(chunk[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                }
            }
        });

        Ok(Self {
            writer: Arc::new(Mutex::new(writer)),
            master: Arc::new(Mutex::new(pair.master)),
            killer: Arc::new(Mutex::new(killer)),
            output: Mutex::new(Some(rx)),
        })
    }

    pub fn take_output(&self) -> Option<Receiver<Vec<u8>>> {
        self.output.lock().take()
    }

    pub fn write(&self, data: &[u8]) -> Result<()> {
        let mut w = self.writer.lock();
        w.write_all(data)?;
        w.flush()?;
        Ok(())
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let _ = self.master.lock().resize(PtySize {
            rows: rows.max(2),
            cols: cols.max(10),
            pixel_width: 0,
            pixel_height: 0,
        });
    }

    pub fn kill(&self) {
        let _ = self.killer.lock().kill();
    }
}

impl Drop for PtyTerminal {
    fn drop(&mut self) {
        self.kill();
    }
}
