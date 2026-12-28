use anyhow::{Context, Result, anyhow};
use parking_lot::Mutex;
use regex::Regex;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::OnceLock;
use std::thread;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFrame {
    pub level: usize,
    pub func: String,
    pub file: Option<PathBuf>,
    pub line: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalVar {
    pub name: String,
    pub var_type: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DebugEvent {
    Stopped {
        file: Option<PathBuf>,
        line: Option<usize>,
        reason: String,
    },
    Running,
    StackFrames(Vec<StackFrame>),
    Locals(Vec<LocalVar>),
    Console(String),
    Exited(String),
}

pub struct GdbSession {
    stdin: Arc<Mutex<ChildStdin>>,
    child: Arc<Mutex<Option<Child>>>,
    pub events: Arc<Mutex<VecDeque<DebugEvent>>>,
}

impl GdbSession {
    pub fn start(
        gdb_bin: &Path,
        binary: &Path,
        working_dir: &Path,
        breakpoints: &[(PathBuf, usize)],
    ) -> Result<Self> {
        let mut child = Command::new(gdb_bin)
            .arg("--interpreter=mi2")
            .arg("--quiet")
            .arg(binary)
            .current_dir(working_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("启动 GDB 失败: {}", gdb_bin.display()))?;

        let stdin = child.stdin.take().ok_or_else(|| anyhow!("gdb stdin 不可用"))?;
        let stdout = child.stdout.take().ok_or_else(|| anyhow!("gdb stdout 不可用"))?;
        let events = Arc::new(Mutex::new(VecDeque::new()));
        let events_reader = events.clone();

        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                for ev in parse_mi_line(&line) {
                    events_reader.lock().push_back(ev);
                }
            }
            events_reader
                .lock()
                .push_back(DebugEvent::Exited("GDB 会话已结束".to_string()));
        });

        let session = Self {
            stdin: Arc::new(Mutex::new(stdin)),
            child: Arc::new(Mutex::new(Some(child))),
            events,
        };

        // Insert initial breakpoints and start execution
        for (file, line) in breakpoints {
            let _ = session.insert_breakpoint(file, *line);
        }
        let _ = session.send_command("-exec-run");

        Ok(session)
    }

    pub fn send_command(&self, cmd: &str) -> Result<()> {
        let mut stdin = self.stdin.lock();
        writeln!(stdin, "{cmd}")?;
        stdin.flush()?;
        Ok(())
    }

    pub fn insert_breakpoint(&self, file: &Path, line: usize) -> Result<()> {
        self.send_command(&format!("-break-insert \"{}:{}\"", file.display(), line))
    }

    pub fn continue_exec(&self) -> Result<()> {
        self.send_command("-exec-continue")
    }

    pub fn step_over(&self) -> Result<()> {
        self.send_command("-exec-next")
    }

    pub fn step_into(&self) -> Result<()> {
        self.send_command("-exec-step")
    }

    pub fn step_out(&self) -> Result<()> {
        self.send_command("-exec-finish")
    }

    pub fn pause(&self) -> Result<()> {
        self.send_command("-exec-interrupt")
    }

    pub fn refresh_state(&self) -> Result<()> {
        self.send_command("-stack-list-frames")?;
        self.send_command("-stack-list-locals --simple-values")
    }

    pub fn stop(&self) {
        let _ = self.send_command("-gdb-exit");
        if let Some(mut child) = self.child.lock().take() {
            let _ = child.kill();
        }
    }

    pub fn drain_events(&self) -> Vec<DebugEvent> {
        let mut q = self.events.lock();
        q.drain(..).collect()
    }
}

impl Drop for GdbSession {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Parse one line of GDB/MI2 output into structured DebugEvents.
pub fn parse_mi_line(line: &str) -> Vec<DebugEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed == "(gdb)" {
        return vec![];
    }

    // Console / target stream output: ~"..." or @"..." or &"..."
    if let Some(rest) = trimmed
        .strip_prefix('~')
        .or_else(|| trimmed.strip_prefix('@'))
        .or_else(|| trimmed.strip_prefix('&'))
    {
        return vec![DebugEvent::Console(unescape_mi_string(rest))];
    }

    if trimmed.starts_with("*running") {
        return vec![DebugEvent::Running];
    }

    if trimmed.starts_with("*stopped") {
        let reason = extract_mi_field(trimmed, "reason").unwrap_or_else(|| "stopped".to_string());
        if reason.starts_with("exited") {
            return vec![DebugEvent::Exited(format!("程序已退出 ({reason})"))];
        }
        let fullname = extract_mi_field(trimmed, "fullname")
            .or_else(|| extract_mi_field(trimmed, "file"))
            .map(PathBuf::from);
        let line_num = extract_mi_field(trimmed, "line").and_then(|s| s.parse::<usize>().ok());
        return vec![DebugEvent::Stopped {
            file: fullname,
            line: line_num,
            reason,
        }];
    }

    if trimmed.starts_with("^done,stack=[") {
        let frames = parse_stack_frames(trimmed);
        return vec![DebugEvent::StackFrames(frames)];
    }

    if trimmed.starts_with("^done,locals=[") {
        let locals = parse_locals(trimmed);
        return vec![DebugEvent::Locals(locals)];
    }

    if trimmed.starts_with("^error,") {
        if let Some(msg) = extract_mi_field(trimmed, "msg") {
            return vec![DebugEvent::Console(format!("[GDB 错误] {msg}"))];
        }
    }

    vec![]
}

fn unescape_mi_string(raw: &str) -> String {
    let inner = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(raw);
    inner
        .replace("\\n", "\n")
        .replace("\\r", "")
        .replace("\\t", "\t")
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}

fn extract_mi_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let mut escaped = false;
    let mut out = String::new();
    for ch in rest.chars() {
        if escaped {
            match ch {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                other => out.push(other),
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn parse_stack_frames(record: &str) -> Vec<StackFrame> {
    static FRAME_RE: OnceLock<Regex> = OnceLock::new();
    let re = FRAME_RE.get_or_init(|| Regex::new(r"frame=\{([^}]*)\}").expect("valid frame regex"));
    let mut frames = Vec::new();
    for cap in re.captures_iter(record) {
        let body = &cap[1];
        let level = extract_mi_field(body, "level")
            .and_then(|s| s.parse().ok())
            .unwrap_or(frames.len());
        let func = extract_mi_field(body, "func").unwrap_or_else(|| "??".to_string());
        let file = extract_mi_field(body, "fullname")
            .or_else(|| extract_mi_field(body, "file"))
            .map(PathBuf::from);
        let line = extract_mi_field(body, "line").and_then(|s| s.parse().ok());
        frames.push(StackFrame {
            level,
            func,
            file,
            line,
        });
    }
    frames
}

fn parse_locals(record: &str) -> Vec<LocalVar> {
    static LOCAL_RE: OnceLock<Regex> = OnceLock::new();
    let re = LOCAL_RE.get_or_init(|| Regex::new(r"\{([^}]*)\}").expect("valid local regex"));
    let mut locals = Vec::new();
    for cap in re.captures_iter(record) {
        let body = &cap[1];
        if let Some(name) = extract_mi_field(body, "name") {
            let var_type = extract_mi_field(body, "type").unwrap_or_default();
            let value = extract_mi_field(body, "value").unwrap_or_else(|| "<complex>".to_string());
            locals.push(LocalVar {
                name,
                var_type,
                value,
            });
        }
    }
    locals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_stopped_breakpoint() {
        let line = r#"*stopped,reason="breakpoint-hit",disp="keep",bkptno="1",frame={addr="0x401136",func="main",args=[],file="main.c",fullname="/tmp/main.c",line="9"}"#;
        let evs = parse_mi_line(line);
        assert_eq!(evs.len(), 1);
        match &evs[0] {
            DebugEvent::Stopped { file, line, reason } => {
                assert_eq!(file.as_deref(), Some(Path::new("/tmp/main.c")));
                assert_eq!(*line, Some(9));
                assert_eq!(reason, "breakpoint-hit");
            }
            _ => panic!("expected Stopped"),
        }
    }

    #[test]
    fn test_parse_stack_and_locals() {
        let stack = r#"^done,stack=[frame={level="0",func="add",fullname="/tmp/main.c",line="4"},frame={level="1",func="main",fullname="/tmp/main.c",line="10"}]"#;
        let evs = parse_mi_line(stack);
        match &evs[0] {
            DebugEvent::StackFrames(frames) => {
                assert_eq!(frames.len(), 2);
                assert_eq!(frames[0].func, "add");
                assert_eq!(frames[1].line, Some(10));
            }
            _ => panic!("expected StackFrames"),
        }

        let locals = r#"^done,locals=[{name="x",type="int",value="19"},{name="y",type="int",value="23"}]"#;
        let evs = parse_mi_line(locals);
        match &evs[0] {
            DebugEvent::Locals(vars) => {
                assert_eq!(vars.len(), 2);
                assert_eq!(vars[0].name, "x");
                assert_eq!(vars[0].value, "19");
            }
            _ => panic!("expected Locals"),
        }
    }
}
