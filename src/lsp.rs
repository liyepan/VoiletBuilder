use crate::toolchain::{CompilerDiagnostic, DiagSeverity};
use anyhow::{Context, Result, anyhow};
use gpui_kit::component::input::{
    CompletionProvider, DefinitionProvider, HoverProvider, Rope, RopeExt,
};
use gpui_kit::{App, Task, Window};
use lsp_types::{
    CompletionContext, CompletionResponse, Hover, LocationLink, Position,
};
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
    pub fn start(clangd_bin: &Path, root_dir: &Path) -> Result<Arc<Self>> {
        let mut child = Command::new(clangd_bin)
            .arg("--background-index")
            .arg("--clang-tidy=false")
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
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Some(msg) = read_lsp_message(&mut reader) {
                if let Some(id) = msg.get("id").and_then(|v| v.as_i64()) {
                    if let Some(tx) = pending_reader.lock().remove(&id) {
                        if let Some(err) = msg.get("error") {
                            let _ = tx.send(Err(anyhow!("LSP error: {err}")));
                        } else {
                            let _ = tx.send(Ok(msg.get("result").cloned().unwrap_or(Value::Null)));
                        }
                    }
                } else if msg.get("method").and_then(|m| m.as_str())
                    == Some("textDocument/publishDiagnostics")
                {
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
                    "completion": {
                        "completionItem": {
                            "snippetSupport": false
                        }
                    },
                    "hover": {
                        "contentFormat": ["markdown", "plaintext"]
                    },
                    "definition": {
                        "linkSupport": true
                    },
                    "publishDiagnostics": {}
                }
            }
        });

        let _ = client.request_blocking("initialize", init_params);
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
        self.send_json(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }))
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
        rx.recv_timeout(std::time::Duration::from_secs(3))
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
                "textDocument": {
                    "uri": uri,
                    "languageId": language_id,
                    "version": 1,
                    "text": text
                }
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
                "textDocument": {
                    "uri": uri,
                    "version": version
                },
                "contentChanges": [{ "text": text }]
            }),
        );
    }

    pub fn did_save(&self, path: &Path) {
        let Some(uri) = path_to_uri(path) else { return };
        let _ = self.notify(
            "textDocument/didSave",
            json!({
                "textDocument": { "uri": uri }
            }),
        );
    }

    pub fn did_close(&self, path: &Path) {
        let Some(uri) = path_to_uri(path) else { return };
        self.versions.lock().remove(path);
        let _ = self.notify(
            "textDocument/didClose",
            json!({
                "textDocument": { "uri": uri }
            }),
        );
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

fn handle_publish_diagnostics(
    params: &Value,
    store: &Arc<Mutex<HashMap<PathBuf, Vec<CompilerDiagnostic>>>>,
    rev: &Arc<AtomicI64>,
) {
    let Some(uri) = params.get("uri").and_then(|v| v.as_str()) else {
        return;
    };
    let Some(path) = uri_to_path(uri) else {
        return;
    };
    let mut parsed = Vec::new();
    if let Some(arr) = params.get("diagnostics").and_then(|v| v.as_array()) {
        for item in arr {
            let line = item
                .pointer("/range/start/line")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize
                + 1;
            let col = item
                .pointer("/range/start/character")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize
                + 1;
            let sev = match item.get("severity").and_then(|v| v.as_u64()) {
                Some(1) => DiagSeverity::Error,
                Some(2) => DiagSeverity::Warning,
                _ => DiagSeverity::Note,
            };
            let msg = item
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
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

pub struct ClangdEditorProvider {
    pub client: Arc<ClangdClient>,
    pub file_path: PathBuf,
}

impl ClangdEditorProvider {
    pub fn new(client: Arc<ClangdClient>, file_path: PathBuf) -> Self {
        Self { client, file_path }
    }

    fn position_for_offset(text: &Rope, offset: usize) -> Position {
        text.offset_to_position(offset)
    }
}

impl CompletionProvider for ClangdEditorProvider {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let client = self.client.clone();
        let uri = path_to_uri(&self.file_path).unwrap_or_default();
        let pos = Self::position_for_offset(text, offset);
        cx.background_executor().spawn(async move {
            let result = client.request_blocking(
                "textDocument/completion",
                json!({
                    "textDocument": { "uri": uri },
                    "position": { "line": pos.line, "character": pos.character }
                }),
            )?;
            if result.is_null() {
                return Ok(CompletionResponse::Array(vec![]));
            }
            let resp: CompletionResponse = serde_json::from_value(result)?;
            Ok(resp)
        })
    }

    fn is_completion_trigger(
        &self,
        _offset: usize,
        new_text: &str,
        _cx: &mut App,
    ) -> bool {
        matches!(new_text, "." | ">" | ":" | "#")
    }
}

impl HoverProvider for ClangdEditorProvider {
    fn hover(
        &self,
        text: &Rope,
        offset: usize,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Option<Hover>>> {
        let client = self.client.clone();
        let uri = path_to_uri(&self.file_path).unwrap_or_default();
        let pos = Self::position_for_offset(text, offset);
        cx.background_executor().spawn(async move {
            let result = client.request_blocking(
                "textDocument/hover",
                json!({
                    "textDocument": { "uri": uri },
                    "position": { "line": pos.line, "character": pos.character }
                }),
            )?;
            if result.is_null() {
                return Ok(None);
            }
            let hover: Hover = serde_json::from_value(result)?;
            Ok(Some(hover))
        })
    }
}

impl DefinitionProvider for ClangdEditorProvider {
    fn definitions(
        &self,
        text: &Rope,
        offset: usize,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Vec<LocationLink>>> {
        let client = self.client.clone();
        let uri = path_to_uri(&self.file_path).unwrap_or_default();
        let pos = Self::position_for_offset(text, offset);
        cx.background_executor().spawn(async move {
            let result = client.request_blocking(
                "textDocument/definition",
                json!({
                    "textDocument": { "uri": uri },
                    "position": { "line": pos.line, "character": pos.character }
                }),
            )?;
            if result.is_null() {
                return Ok(vec![]);
            }
            if let Ok(links) = serde_json::from_value::<Vec<LocationLink>>(result.clone()) {
                return Ok(links);
            }
            if let Ok(locs) = serde_json::from_value::<Vec<lsp_types::Location>>(result.clone()) {
                return Ok(locs
                    .into_iter()
                    .map(|l| LocationLink {
                        origin_selection_range: None,
                        target_uri: l.uri,
                        target_range: l.range,
                        target_selection_range: l.range,
                    })
                    .collect());
            }
            if let Ok(loc) = serde_json::from_value::<lsp_types::Location>(result) {
                return Ok(vec![LocationLink {
                    origin_selection_range: None,
                    target_uri: loc.uri,
                    target_range: loc.range,
                    target_selection_range: loc.range,
                }]);
            }
            Ok(vec![])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_lsp_framing_roundtrip() {
        let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" });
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
}
