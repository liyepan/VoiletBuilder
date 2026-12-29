use crate::toolchain::{CompilerDiagnostic, DiagSeverity};
use anyhow::{Context, Result, anyhow};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;
use url::Url;

pub fn path_to_uri(path: &Path) -> Option<String> {
    Url::from_file_path(path).ok().map(|u| u.to_string())
}

pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    Url::parse(uri).ok().and_then(|u| u.to_file_path().ok())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspCompletion {
    pub label: String,
    pub detail: String,
    pub insert_text: String,
    pub kind: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspLocation {
    pub path: PathBuf,
    /// 1-based
    pub line: usize,
    /// 1-based
    pub column: usize,
}

pub struct ClangdClient {
    stdin: Arc<Mutex<ChildStdin>>,
    child: Arc<Mutex<Option<Child>>>,
    next_id: AtomicI64,
    pending: Arc<Mutex<HashMap<i64, Sender<Result<Value>>>>>,
    pub diagnostics: Arc<Mutex<HashMap<PathBuf, Vec<CompilerDiagnostic>>>>,
    pub diag_revision: Arc<AtomicI64>,
    versions: Arc<Mutex<HashMap<PathBuf, i32>>>,
}

impl ClangdClient {
    pub fn start(clangd_bin: &Path, root_dir: &Path, compile_commands_dir: Option<&Path>) -> Result<Arc<Self>> {
        let mut cmd = Command::new(clangd_bin);
        crate::buildsys::hide_console(&mut cmd);
        cmd.arg("--background-index").arg("--clang-tidy=false");
        if let Some(dir) = compile_commands_dir {
            cmd.arg(format!("--compile-commands-dir={}", dir.display()));
        }
        let mut child = cmd
            .current_dir(root_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("启动 clangd 失败: {}", clangd_bin.display()))?;

        let stdin = child.stdin.take().ok_or_else(|| anyhow!("clangd stdin 不可用"))?;
        let stdout = child.stdout.take().ok_or_else(|| anyhow!("clangd stdout 不可用"))?;

        let client = Arc::new(Self {
            stdin: Arc::new(Mutex::new(stdin)),
            child: Arc::new(Mutex::new(Some(child))),
            next_id: AtomicI64::new(1),
            pending: Arc::new(Mutex::new(HashMap::new())),
            diagnostics: Arc::new(Mutex::new(HashMap::new())),
            diag_revision: Arc::new(AtomicI64::new(0)),
            versions: Arc::new(Mutex::new(HashMap::new())),
        });

        let pending_reader = client.pending.clone();
        let diags_reader = client.diagnostics.clone();
        let rev_reader = client.diag_revision.clone();
        let stdin_responder = client.stdin.clone();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Some(msg) = read_lsp_message(&mut reader) {
                let id = msg.get("id").cloned();
                let method = msg.get("method").and_then(|m| m.as_str()).map(str::to_string);
                if let (Some(id), Some(_)) = (&id, &method) {
                    let reply = json!({ "jsonrpc": "2.0", "id": id, "result": Value::Null });
                    let payload = encode_lsp_message(&reply);
                    let mut stdin = stdin_responder.lock();
                    let _ = stdin.write_all(&payload);
                    let _ = stdin.flush();
                    continue;
                }
                if let Some(id) = id.as_ref().and_then(|v| v.as_i64()) {
                    if let Some(tx) = pending_reader.lock().remove(&id) {
                        if let Some(err) = msg.get("error") {
                            let _ = tx.send(Err(anyhow!("LSP error: {err}")));
                        } else {
                            let _ = tx.send(Ok(msg.get("result").cloned().unwrap_or(Value::Null)));
                        }
                    }
                } else if method.as_deref() == Some("textDocument/publishDiagnostics") {
                    if let Some(params) = msg.get("params") {
                        handle_publish_diagnostics(params, &diags_reader, &rev_reader);
                    }
                }
            }
        });

        let root_uri = path_to_uri(root_dir).unwrap_or_else(|| "file:///".to_string());
        let init_params = json!({
            "processId": std::process::id(),
            "rootUri": root_uri,
            "capabilities": {
                "textDocument": {
                    "completion": { "completionItem": { "snippetSupport": false } },
                    "hover": { "contentFormat": ["markdown", "plaintext"] },
                    "definition": { "linkSupport": true },
                    "publishDiagnostics": {}
                }
            }
        });
        client.request_blocking("initialize", init_params)?;
        let _ = client.notify("initialized", json!({}));
        Ok(client)
    }

    fn send_json(&self, value: &Value) -> Result<()> {
        let payload = encode_lsp_message(value);
        let mut stdin = self.stdin.lock();
        stdin.write_all(&payload)?;
        stdin.flush()?;
        Ok(())
    }

    pub fn notify(&self, method: &str, params: Value) -> Result<()> {
        self.send_json(&json!({ "jsonrpc": "2.0", "method": method, "params": params }))
    }

    pub fn request_blocking(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().insert(id, tx);
        if let Err(err) = self.send_json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        })) {
            self.pending.lock().remove(&id);
            return Err(err);
        }
        rx.recv_timeout(std::time::Duration::from_secs(4))
            .map_err(|_| {
                self.pending.lock().remove(&id);
                anyhow!("clangd 请求超时: {method}")
            })?
    }

    pub fn did_open(&self, path: &Path, language_id: &str, text: &str) {
        let Some(uri) = path_to_uri(path) else { return };
        self.versions.lock().insert(path.to_path_buf(), 1);
        let _ = self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": { "uri": uri, "languageId": language_id, "version": 1, "text": text }
            }),
        );
    }

    pub fn did_change(&self, path: &Path, text: &str) {
        let Some(uri) = path_to_uri(path) else { return };
        let version = {
            let mut map = self.versions.lock();
            let v = map.entry(path.to_path_buf()).or_insert(0);
            *v += 1;
            *v
        };
        let _ = self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [{ "text": text }]
            }),
        );
    }

    pub fn did_save(&self, path: &Path, text: &str) {
        let Some(uri) = path_to_uri(path) else { return };
        let _ = self.notify(
            "textDocument/didSave",
            json!({ "textDocument": { "uri": uri }, "text": text }),
        );
    }

    pub fn did_close(&self, path: &Path) {
        let Some(uri) = path_to_uri(path) else { return };
        self.versions.lock().remove(path);
        let _ = self.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri } }));
    }

    /// line and character are 0-based LSP positions.
    pub fn completion(&self, path: &Path, line: u32, character: u32) -> Vec<LspCompletion> {
        let Some(uri) = path_to_uri(path) else { return vec![] };
        let Ok(result) = self.request_blocking(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": character }
            }),
        ) else {
            return vec![];
        };
        parse_completions(&result)
    }

    pub fn hover(&self, path: &Path, line: u32, character: u32) -> Option<String> {
        let uri = path_to_uri(path)?;
        let result = self
            .request_blocking(
                "textDocument/hover",
                json!({
                    "textDocument": { "uri": uri },
                    "position": { "line": line, "character": character }
                }),
            )
            .ok()?;
        hover_text(&result)
    }

    pub fn definition(&self, path: &Path, line: u32, character: u32) -> Option<LspLocation> {
        let uri = path_to_uri(path)?;
        let result = self
            .request_blocking(
                "textDocument/definition",
                json!({
                    "textDocument": { "uri": uri },
                    "position": { "line": line, "character": character }
                }),
            )
            .ok()?;
        parse_definition(&result)
    }

    pub fn shutdown(&self) {
        let _ = self.notify("exit", Value::Null);
        if let Some(mut child) = self.child.lock().take() {
            let _ = child.kill();
        }
    }
}

impl Drop for ClangdClient {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn parse_completions(result: &Value) -> Vec<LspCompletion> {
    let items = if let Some(arr) = result.as_array() {
        arr.clone()
    } else if let Some(arr) = result.get("items").and_then(|v| v.as_array()) {
        arr.clone()
    } else {
        return vec![];
    };
    items
        .iter()
        .filter_map(|item| {
            let label = item.get("label")?.as_str()?.trim().to_string();
            let detail = item.get("detail").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let insert_text = item
                .get("insertText")
                .and_then(|v| v.as_str())
                .map(strip_snippet)
                .unwrap_or_else(|| label.clone());
            let kind = item.get("kind").and_then(|v| v.as_u64()).unwrap_or(1);
            Some(LspCompletion { label, detail, insert_text, kind })
        })
        .take(80)
        .collect()
}

fn strip_snippet(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '$' {
            if chars.peek() == Some(&'{') {
                chars.next();
                let mut inner = String::new();
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                    inner.push(c);
                }
                if let Some((_, default)) = inner.split_once(':') {
                    out.push_str(default);
                }
            } else {
                while chars.peek().is_some_and(|c| c.is_ascii_digit()) {
                    chars.next();
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn hover_text(result: &Value) -> Option<String> {
    let contents = result.get("contents")?;
    let text = markup_text(contents)?;
    let cleaned = text.replace("```cpp", "").replace("```c", "").replace("```", "");
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() { None } else { Some(cleaned) }
}

fn markup_text(value: &Value) -> Option<String> {
    if let Some(s) = value.as_str() {
        return Some(s.to_string());
    }
    if let Some(s) = value.get("value").and_then(|v| v.as_str()) {
        return Some(s.to_string());
    }
    if let Some(arr) = value.as_array() {
        let parts: Vec<String> = arr.iter().filter_map(markup_text).collect();
        return Some(parts.join("\n"));
    }
    None
}

pub fn parse_definition(result: &Value) -> Option<LspLocation> {
    let first = if let Some(arr) = result.as_array() {
        arr.first()?
    } else {
        result
    };
    let uri = first.get("uri").or_else(|| first.get("targetUri")).and_then(|v| v.as_str())?;
    let range = first
        .get("targetSelectionRange")
        .or_else(|| first.get("range"))
        .or_else(|| first.get("targetRange"))?;
    let line = range.pointer("/start/line").and_then(|v| v.as_u64()).unwrap_or(0) as usize + 1;
    let column = range.pointer("/start/character").and_then(|v| v.as_u64()).unwrap_or(0) as usize + 1;
    Some(LspLocation { path: uri_to_path(uri)?, line, column })
}

fn handle_publish_diagnostics(
    params: &Value,
    store: &Arc<Mutex<HashMap<PathBuf, Vec<CompilerDiagnostic>>>>,
    rev: &Arc<AtomicI64>,
) {
    let Some(uri) = params.get("uri").and_then(|v| v.as_str()) else { return };
    let Some(path) = uri_to_path(uri) else { return };
    let mut parsed = Vec::new();
    if let Some(arr) = params.get("diagnostics").and_then(|v| v.as_array()) {
        for item in arr {
            let line = item.pointer("/range/start/line").and_then(|v| v.as_u64()).unwrap_or(0) as usize + 1;
            let col = item.pointer("/range/start/character").and_then(|v| v.as_u64()).unwrap_or(0) as usize + 1;
            let sev = match item.get("severity").and_then(|v| v.as_u64()) {
                Some(1) => DiagSeverity::Error,
                Some(2) => DiagSeverity::Warning,
                _ => DiagSeverity::Note,
            };
            let msg = item.get("message").and_then(|v| v.as_str()).unwrap_or("").to_string();
            parsed.push(CompilerDiagnostic {
                file: path.clone(),
                line,
                column: col,
                severity: sev,
                message: msg,
                source: "clangd".to_string(),
            });
        }
    }
    store.lock().insert(path, parsed);
    rev.fetch_add(1, Ordering::Relaxed);
}

pub fn encode_lsp_message(value: &Value) -> Vec<u8> {
    let body = serde_json::to_vec(value).unwrap_or_default();
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    let mut out = Vec::with_capacity(header.len() + body.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&body);
    out
}

pub fn read_lsp_message<R: BufRead>(reader: &mut R) -> Option<Value> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).ok()?;
        if n == 0 {
            return None;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            content_length = rest.trim().parse::<usize>().ok();
        }
    }
    let len = content_length?;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_lsp_framing_roundtrip() {
        let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "note": "中文" });
        let bytes = encode_lsp_message(&msg);
        let mut cursor = Cursor::new(bytes);
        let decoded = read_lsp_message(&mut cursor).unwrap();
        assert_eq!(decoded, msg);
    }

    #[test]
    fn test_uri_roundtrip() {
        let path = std::env::temp_dir().join("voilet_test.c");
        let uri = path_to_uri(&path).unwrap();
        let back = uri_to_path(&uri).unwrap();
        assert_eq!(back, path);
    }

    #[test]
    fn test_completion_and_definition_parsing() {
        let comps = parse_completions(&json!([
            { "label": "printf", "detail": "int printf(...)", "insertText": "printf(x)", "kind": 3 }
        ]));
        assert_eq!(comps.len(), 1);
        assert_eq!(comps[0].insert_text, "printf(x)");
        assert_eq!(strip_snippet("printf(${1:fmt})"), "printf(fmt)");

        let path = std::env::temp_dir().join("def.c");
        let uri = path_to_uri(&path).unwrap();
        let loc = parse_definition(&json!([{
            "targetUri": uri,
            "targetSelectionRange": { "start": { "line": 4, "character": 2 } }
        }]))
        .unwrap();
        assert_eq!(loc.line, 5);
        assert_eq!(loc.column, 3);
    }
}
