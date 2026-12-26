package com.voilet.builder.lsp

import com.voilet.builder.toolchain.Diagnostic
import com.voilet.builder.toolchain.DiagnosticSeverity
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.net.URI
import java.nio.charset.StandardCharsets
import java.nio.file.Path
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

data class LspCompletionItem(
    val label: String,
    val detail: String = "",
    val insertText: String = label,
)

data class LspLocation(
    val path: Path,
    val line: Int,
    val column: Int,
)

object LspUri {
    fun pathToUri(path: Path): String = path.toAbsolutePath().normalize().toUri().toString()

    fun uriToPath(uri: String): Path? = runCatching {
        Path.of(URI.create(uri)).normalize()
    }.getOrNull()
}

object LspFraming {
    fun encodeMessage(jsonBody: String): ByteArray {
        val bodyBytes = jsonBody.toByteArray(StandardCharsets.UTF_8)
        val header = ("Content-Length: " + bodyBytes.size + "\r\n\r\n").toByteArray(StandardCharsets.US_ASCII)
        val out = ByteArray(header.size + bodyBytes.size)
        System.arraycopy(header, 0, out, 0, header.size)
        System.arraycopy(bodyBytes, 0, out, header.size, bodyBytes.size)
        return out
    }

    fun readMessage(input: InputStream): String? {
        var contentLength = -1
        while (true) {
            val line = readHeaderLine(input) ?: return null
            if (line.isEmpty()) break
            if (line.startsWith("Content-Length:", ignoreCase = true)) {
                contentLength = line.substringAfter(':').trim().toIntOrNull() ?: -1
            }
        }
        if (contentLength <= 0) return null
        val buffer = ByteArray(contentLength)
        var offset = 0
        while (offset < contentLength) {
            val n = input.read(buffer, offset, contentLength - offset)
            if (n < 0) return null
            offset += n
        }
        return String(buffer, StandardCharsets.UTF_8)
    }

    private fun readHeaderLine(input: InputStream): String? {
        val baos = ByteArrayOutputStream()
        var prev = -1
        while (true) {
            val b = input.read()
            if (b < 0) return if (baos.size() == 0) null else baos.toString(StandardCharsets.US_ASCII)
            if (prev == '\r'.code && b == '\n'.code) {
                val bytes = baos.toByteArray()
                return String(bytes, 0, (bytes.size - 1).coerceAtLeast(0), StandardCharsets.US_ASCII)
            }
            baos.write(b)
            prev = b
        }
    }
}

class ClangdClient(
    private val scope: CoroutineScope,
    private val onDiagnostics: (Path, List<Diagnostic>) -> Unit,
    private val onStatus: (String) -> Unit,
) {
    private val json = Json { ignoreUnknownKeys = true }
    private val idCounter = AtomicInteger(1)
    private val pending = ConcurrentHashMap<Int, CompletableDeferred<JsonElement?>>()
    private val writeLock = Any()

    @Volatile
    private var process: Process? = null
    @Volatile
    private var stdin: OutputStream? = null
    private var readerJob: Job? = null

    val isRunning: Boolean
        get() = process?.isAlive == true

    fun start(clangdPath: String?, workspaceRoot: Path) {
        stop()
        if (clangdPath.isNullOrBlank()) {
            onStatus("clangd 未安装，LSP 已自动降级")
            return
        }
        runCatching {
            val pb = ProcessBuilder(clangdPath, "--background-index", "--clang-tidy=false")
                .directory(workspaceRoot.toFile())
            val proc = pb.start()
            process = proc
            stdin = proc.outputStream
            readerJob = scope.launch(Dispatchers.IO) {
                val input = BufferedInputStream(proc.inputStream)
                while (isActive && proc.isAlive) {
                    val body = LspFraming.readMessage(input) ?: break
                    handleIncoming(body)
                }
            }
            scope.launch(Dispatchers.IO) {
                val initParams = buildJsonObject {
                    put("processId", ProcessHandle.current().pid())
                    put("rootUri", LspUri.pathToUri(workspaceRoot))
                    put("capabilities", buildJsonObject {})
                }
                val resp = sendRequest("initialize", initParams)
                if (resp != null) {
                    sendNotification("initialized", buildJsonObject {})
                    onStatus("clangd LSP 已就绪")
                }
            }
        }.onFailure { err ->
            onStatus("clangd 启动失败: " + err.message)
            stop()
        }
    }

    fun didOpen(path: Path, text: String, version: Int = 1) {
        if (!isRunning) return
        val lang = when (path.fileName.toString().substringAfterLast('.', "").lowercase()) {
            "cpp", "cc", "cxx", "hpp" -> "cpp"
            else -> "c"
        }
        sendNotification(
            "textDocument/didOpen",
            buildJsonObject {
                put("textDocument", buildJsonObject {
                    put("uri", LspUri.pathToUri(path))
                    put("languageId", lang)
                    put("version", version)
                    put("text", text)
                })
            },
        )
    }

    fun didChange(path: Path, text: String, version: Int) {
        if (!isRunning) return
        sendNotification(
            "textDocument/didChange",
            buildJsonObject {
                put("textDocument", buildJsonObject {
                    put("uri", LspUri.pathToUri(path))
                    put("version", version)
                })
                put("contentChanges", buildJsonArray {
                    add(buildJsonObject { put("text", text) })
                })
            },
        )
    }

    fun didSave(path: Path, text: String) {
        if (!isRunning) return
        sendNotification(
            "textDocument/didSave",
            buildJsonObject {
                put("textDocument", buildJsonObject {
                    put("uri", LspUri.pathToUri(path))
                })
                put("text", text)
            },
        )
    }

    suspend fun requestCompletion(path: Path, line0: Int, col0: Int): List<LspCompletionItem> {
        if (!isRunning) return emptyList()
        val params = buildJsonObject {
            put("textDocument", buildJsonObject { put("uri", LspUri.pathToUri(path)) })
            put("position", buildJsonObject {
                put("line", line0.coerceAtLeast(0))
                put("character", col0.coerceAtLeast(0))
            })
        }
        val result = sendRequest("textDocument/completion", params) ?: return emptyList()
        val items = when (result) {
            is JsonObject -> result["items"]?.jsonArray
            else -> runCatching { result.jsonArray }.getOrNull()
        } ?: return emptyList()

        return items.take(25).mapNotNull { elem ->
            val obj = elem as? JsonObject ?: return@mapNotNull null
            val label = obj["label"]?.jsonPrimitive?.content ?: return@mapNotNull null
            val detail = obj["detail"]?.jsonPrimitive?.content ?: ""
            val insertText = obj["insertText"]?.jsonPrimitive?.content ?: label
            LspCompletionItem(label = label, detail = detail, insertText = insertText)
        }
    }

    suspend fun requestHover(path: Path, line0: Int, col0: Int): String? {
        if (!isRunning) return null
        val params = buildJsonObject {
            put("textDocument", buildJsonObject { put("uri", LspUri.pathToUri(path)) })
            put("position", buildJsonObject {
                put("line", line0.coerceAtLeast(0))
                put("character", col0.coerceAtLeast(0))
            })
        }
        val result = sendRequest("textDocument/hover", params) as? JsonObject ?: return null
        val contents = result["contents"] ?: return null
        return when (contents) {
            is JsonObject -> contents["value"]?.jsonPrimitive?.content
            is JsonPrimitive -> contents.content
            else -> contents.toString()
        }
    }

    suspend fun requestDefinition(path: Path, line0: Int, col0: Int): LspLocation? {
        if (!isRunning) return null
        val params = buildJsonObject {
            put("textDocument", buildJsonObject { put("uri", LspUri.pathToUri(path)) })
            put("position", buildJsonObject {
                put("line", line0.coerceAtLeast(0))
                put("character", col0.coerceAtLeast(0))
            })
        }
        val result = sendRequest("textDocument/definition", params) ?: return null
        val locObj = when (result) {
            is JsonObject -> result
            else -> runCatching { result.jsonArray.firstOrNull()?.jsonObject }.getOrNull()
        } ?: return null
        val uri = locObj["uri"]?.jsonPrimitive?.content ?: return null
        val range = locObj["range"]?.jsonObject ?: return null
        val start = range["start"]?.jsonObject ?: return null
        val targetPath = LspUri.uriToPath(uri) ?: return null
        val line = (start["line"]?.jsonPrimitive?.intOrNull ?: 0) + 1
        val col = (start["character"]?.jsonPrimitive?.intOrNull ?: 0) + 1
        return LspLocation(targetPath, line, col)
    }

    private suspend fun sendRequest(method: String, params: JsonObject): JsonElement? {
        val id = idCounter.getAndIncrement()
        val deferred = CompletableDeferred<JsonElement?>()
        pending[id] = deferred
        val payload = buildJsonObject {
            put("jsonrpc", "2.0")
            put("id", id)
            put("method", method)
            put("params", params)
        }
        sendRaw(payload.toString())
        return withTimeoutOrNull(3000) { deferred.await() }.also { pending.remove(id) }
    }

    private fun sendNotification(method: String, params: JsonObject) {
        val payload = buildJsonObject {
            put("jsonrpc", "2.0")
            put("method", method)
            put("params", params)
        }
        sendRaw(payload.toString())
    }

    private fun sendRaw(body: String) {
        val out = stdin ?: return
        synchronized(writeLock) {
            runCatching {
                out.write(LspFraming.encodeMessage(body))
                out.flush()
            }
        }
    }

    private fun handleIncoming(body: String) {
        val root = runCatching { json.parseToJsonElement(body).jsonObject }.getOrNull() ?: return
        val id = root["id"]?.jsonPrimitive?.intOrNull
        if (id != null) {
            pending.remove(id)?.complete(root["result"])
            return
        }
        val method = root["method"]?.jsonPrimitive?.content ?: return
        if (method == "textDocument/publishDiagnostics") {
            val params = root["params"]?.jsonObject ?: return
            val uri = params["uri"]?.jsonPrimitive?.content ?: return
            val path = LspUri.uriToPath(uri) ?: return
            val list = params["diagnostics"]?.jsonArray?.mapNotNull { elem ->
                val obj = elem as? JsonObject ?: return@mapNotNull null
                val msg = obj["message"]?.jsonPrimitive?.content ?: return@mapNotNull null
                val start = obj["range"]?.jsonObject?.get("start")?.jsonObject
                val line = (start?.get("line")?.jsonPrimitive?.intOrNull ?: 0) + 1
                val col = (start?.get("character")?.jsonPrimitive?.intOrNull ?: 0) + 1
                val severity = when (obj["severity"]?.jsonPrimitive?.intOrNull) {
                    1 -> DiagnosticSeverity.ERROR
                    2 -> DiagnosticSeverity.WARNING
                    else -> DiagnosticSeverity.NOTE
                }
                Diagnostic(
                    file = path,
                    fileDisplay = path.fileName.toString(),
                    line = line,
                    column = col,
                    severity = severity,
                    message = msg,
                    source = "clangd",
                )
            } ?: emptyList()
            onDiagnostics(path, list)
        }
    }

    fun stop() {
        readerJob?.cancel()
        readerJob = null
        pending.values.forEach { it.cancel() }
        pending.clear()
        runCatching { stdin?.close() }
        stdin = null
        runCatching { process?.destroyForcibly() }
        process = null
    }
}
