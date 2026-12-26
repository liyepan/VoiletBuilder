package com.voilet.builder

import com.voilet.builder.debugger.GdbMiParser
import com.voilet.builder.debugger.GdbMiRecord
import com.voilet.builder.editor.CSyntaxHighlighter
import com.voilet.builder.editor.SyntaxTokenType
import com.voilet.builder.lsp.LspFraming
import com.voilet.builder.lsp.LspUri
import com.voilet.builder.project.ProjectKind
import com.voilet.builder.project.ProjectManager
import com.voilet.builder.project.ProjectTemplate
import com.voilet.builder.toolchain.BuildConfig
import com.voilet.builder.toolchain.BuildMode
import com.voilet.builder.toolchain.BuildPlanner
import com.voilet.builder.toolchain.CompilerChoice
import com.voilet.builder.toolchain.DiagnosticParser
import com.voilet.builder.toolchain.DiagnosticSeverity
import com.voilet.builder.toolchain.ToolchainInfo
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import java.io.ByteArrayInputStream
import java.nio.file.Path
import kotlin.io.path.exists

class VoiletBuilderTests {

    @Test
    fun testProjectTemplatesAndDetection(@TempDir tempDir: Path) {
        val cmakeDir = ProjectManager.createProjectFromTemplate(tempDir, "demo_cmake", ProjectTemplate.CMAKE)
        assertEquals(ProjectKind.CMAKE, ProjectManager.detectProjectKind(cmakeDir))
        assertTrue(cmakeDir.resolve("CMakeLists.txt").exists())
        assertTrue(cmakeDir.resolve("src/main.c").exists())

        val makeDir = ProjectManager.createProjectFromTemplate(tempDir, "demo_make", ProjectTemplate.MAKEFILE)
        assertEquals(ProjectKind.MAKEFILE, ProjectManager.detectProjectKind(makeDir))
        assertTrue(makeDir.resolve("Makefile").exists())

        val singleDir = ProjectManager.createProjectFromTemplate(tempDir, "demo_single", ProjectTemplate.SINGLE_FILE)
        assertEquals(ProjectKind.SINGLE_FILE, ProjectManager.detectProjectKind(singleDir))
        assertTrue(singleDir.resolve("main.c").exists())

        val tree = ProjectManager.scanFileTree(cmakeDir)
        assertTrue(tree.any { it.name == "CMakeLists.txt" && !it.isDirectory })
        assertTrue(tree.any { it.name == "src" && it.isDirectory && it.children.any { c -> c.name == "main.c" } })
    }

    @Test
    fun testDiagnosticParserUnixAndWindows(@TempDir tempDir: Path) {
        val err = DiagnosticParser.parseLine("src/main.c:14:9: error: expected ';' before 'return'", tempDir)
        assertNotNull(err)
        assertEquals(14, err!!.line)
        assertEquals(9, err.column)
        assertEquals(DiagnosticSeverity.ERROR, err.severity)
        assertEquals("expected ';' before 'return'", err.message)
        assertEquals(tempDir.resolve("src/main.c").normalize(), err.file)

        val warn = DiagnosticParser.parseLine("C:\\work\\app.c:22:3: warning: unused variable 'x'", null)
        assertNotNull(warn)
        assertEquals(22, warn!!.line)
        assertEquals(3, warn.column)
        assertEquals(DiagnosticSeverity.WARNING, warn.severity)
        assertEquals("unused variable 'x'", warn.message)
    }

    @Test
    fun testBuildPlannerCommands(@TempDir tempDir: Path) {
        val tools = ToolchainInfo(
            gcc = "/usr/bin/gcc",
            clang = "/usr/bin/clang",
            cmake = "/usr/bin/cmake",
            make = "/usr/bin/make",
            ninja = "/usr/bin/ninja",
        )

        val cmakeDir = ProjectManager.createProjectFromTemplate(tempDir, "app1", ProjectTemplate.CMAKE)
        val cmakePlan = BuildPlanner.planBuild(
            root = cmakeDir,
            kind = ProjectKind.CMAKE,
            config = BuildConfig(mode = BuildMode.DEBUG, compiler = CompilerChoice.GCC),
            tools = tools,
        )
        assertEquals(2, cmakePlan.steps.size)
        assertTrue(cmakePlan.steps[0].command.contains("-DCMAKE_BUILD_TYPE=Debug"))
        assertTrue(cmakePlan.steps[0].command.contains("Ninja"))

        val singleDir = ProjectManager.createProjectFromTemplate(tempDir, "app2", ProjectTemplate.SINGLE_FILE)
        val singlePlan = BuildPlanner.planBuild(
            root = singleDir,
            kind = ProjectKind.SINGLE_FILE,
            config = BuildConfig(mode = BuildMode.RELEASE, compiler = CompilerChoice.CLANG, extraFlags = "-lm"),
            tools = tools,
        )
        assertEquals(1, singlePlan.steps.size)
        val cmd = singlePlan.steps[0].command
        assertEquals("/usr/bin/clang", cmd.first())
        assertTrue(cmd.contains("-O2"))
        assertTrue(cmd.contains("-lm"))
    }

    @Test
    fun testCSyntaxHighlighterTokenizer() {
        val code = """
            #include <stdio.h>
            // greet user
            int main(void) {
                printf("hi %d\n", 42);
                return 0;
            }
        """.trimIndent()
        val tokens = CSyntaxHighlighter.tokenize(code, "main.c")
        assertTrue(tokens.any { it.type == SyntaxTokenType.PREPROCESSOR })
        assertTrue(tokens.any { it.type == SyntaxTokenType.COMMENT })
        assertTrue(tokens.any { it.type == SyntaxTokenType.TYPE })
        assertTrue(tokens.any { it.type == SyntaxTokenType.KEYWORD })
        assertTrue(tokens.any { it.type == SyntaxTokenType.STRING })
        assertTrue(tokens.any { it.type == SyntaxTokenType.NUMBER })
        assertTrue(tokens.any { it.type == SyntaxTokenType.FUNCTION })
    }

    @Test
    fun testLspFramingAndUriRoundtrip(@TempDir tempDir: Path) {
        val body = """{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"note":"中文测试"}}"""
        val framed = LspFraming.encodeMessage(body)
        val decoded = LspFraming.readMessage(ByteArrayInputStream(framed))
        assertEquals(body, decoded)

        val file = tempDir.resolve("hello.c")
        val uri = LspUri.pathToUri(file)
        assertTrue(uri.startsWith("file://"))
        assertEquals(file.toAbsolutePath().normalize(), LspUri.uriToPath(uri))
    }

    @Test
    fun testGdbMi2Parser() {
        val stopped = GdbMiParser.parseLine(
            """*stopped,reason="breakpoint-hit",frame={addr="0x00401122",func="main",file="main.c",fullname="/tmp/main.c",line="10"}"""
        )
        assertTrue(stopped is GdbMiRecord.ExecAsync)
        stopped as GdbMiRecord.ExecAsync
        assertEquals("stopped", stopped.eventClass)
        assertEquals("breakpoint-hit", GdbMiParser.extractField(stopped.body, "reason"))
        assertEquals("/tmp/main.c", GdbMiParser.extractField(stopped.body, "fullname"))
        assertEquals("10", GdbMiParser.extractField(stopped.body, "line"))

        val frames = GdbMiParser.parseStackFrames(
            """stack=[frame={level="0",func="add",file="main.c",fullname="/tmp/main.c",line="4"},frame={level="1",func="main",file="main.c",fullname="/tmp/main.c",line="10"}]"""
        )
        assertEquals(2, frames.size)
        assertEquals("add", frames[0].function)
        assertEquals(4, frames[0].line)

        val locals = GdbMiParser.parseLocals("""variables=[{name="x",value="18"},{name="y",value="24"}]""")
        assertEquals(2, locals.size)
        assertEquals("x", locals[0].name)
        assertEquals("18", locals[0].value)
    }
}
