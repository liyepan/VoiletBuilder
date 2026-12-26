package com.voilet.builder.editor

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import com.voilet.builder.theme.SyntaxColors

enum class SyntaxTokenType {
    KEYWORD,
    TYPE,
    PREPROCESSOR,
    STRING,
    CHAR,
    COMMENT,
    NUMBER,
    FUNCTION,
    OPERATOR,
    PLAIN,
}

data class SyntaxToken(
    val start: Int,
    val end: Int,
    val type: SyntaxTokenType,
)

object CSyntaxHighlighter {
    private val cKeywords = setOf(
        "auto", "break", "case", "const", "continue", "default", "do", "else",
        "enum", "extern", "for", "goto", "if", "inline", "register", "restrict",
        "return", "sizeof", "static", "struct", "switch", "typedef", "union",
        "volatile", "while", "_Alignas", "_Alignof", "_Atomic", "_Generic",
        "_Noreturn", "_Static_assert", "_Thread_local", "nullptr", "true", "false",
        "NULL", "class", "namespace", "template", "typename", "using", "public",
        "private", "protected", "virtual", "override", "new", "delete",
    )

    private val cTypes = setOf(
        "void", "char", "short", "int", "long", "float", "double", "signed", "unsigned",
        "bool", "_Bool", "size_t", "ssize_t", "ptrdiff_t", "intptr_t", "uintptr_t",
        "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t", "uint32_t", "uint64_t",
        "FILE", "va_list", "time_t", "wchar_t",
    )

    private val cmakeKeywords = setOf(
        "cmake_minimum_required", "project", "set", "add_executable", "add_library",
        "target_link_libraries", "target_include_directories", "target_compile_options",
        "target_compile_definitions", "find_package", "include", "if", "elseif", "else",
        "endif", "foreach", "endforeach", "function", "endfunction", "option", "message",
        "install", "add_subdirectory", "PRIVATE", "PUBLIC", "INTERFACE", "ON", "OFF",
        "REQUIRED", "LANGUAGES", "VERSION",
    )

    private val makeKeywords = setOf(
        "ifeq", "ifneq", "ifdef", "ifndef", "else", "endif", "include", "export",
        "override", "define", "endef", ".PHONY", ".DEFAULT_GOAL",
    )

    fun tokenize(text: String, fileNameOrExt: String = "c"): List<SyntaxToken> {
        val lower = fileNameOrExt.lowercase()
        return when {
            lower == "cmakelists.txt" || lower.endsWith(".cmake") -> tokenizeHashLang(text, cmakeKeywords)
            lower == "makefile" || lower == "gnumakefile" || lower.endsWith(".mk") -> tokenizeHashLang(text, makeKeywords)
            else -> tokenizeC(text)
        }
    }

    private fun tokenizeHashLang(text: String, keywords: Set<String>): List<SyntaxToken> {
        val tokens = mutableListOf<SyntaxToken>()
        val n = text.length
        var i = 0
        while (i < n) {
            val ch = text[i]
            when {
                ch == '#' -> {
                    val start = i
                    while (i < n && text[i] != '\n') i++
                    tokens += SyntaxToken(start, i, SyntaxTokenType.COMMENT)
                }
                ch == '"' -> {
                    val start = i++
                    while (i < n) {
                        if (text[i] == '\\' && i + 1 < n) {
                            i += 2
                        } else if (text[i] == '"') {
                            i++
                            break
                        } else {
                            i++
                        }
                    }
                    tokens += SyntaxToken(start, i, SyntaxTokenType.STRING)
                }
                ch == '$' && i + 1 < n && (text[i + 1] == '{' || text[i + 1] == '(') -> {
                    val close = if (text[i + 1] == '{') '}' else ')'
                    val start = i
                    i += 2
                    while (i < n && text[i] != close && text[i] != '\n') i++
                    if (i < n && text[i] == close) i++
                    tokens += SyntaxToken(start, i, SyntaxTokenType.PREPROCESSOR)
                }
                ch.isLetter() || ch == '_' || ch == '.' -> {
                    val start = i++
                    while (i < n && (text[i].isLetterOrDigit() || text[i] == '_' || text[i] == '.')) i++
                    val word = text.substring(start, i)
                    if (word in keywords || word.lowercase() in keywords) {
                        tokens += SyntaxToken(start, i, SyntaxTokenType.KEYWORD)
                    }
                }
                ch.isDigit() -> {
                    val start = i++
                    while (i < n && (text[i].isDigit() || text[i] == '.')) i++
                    tokens += SyntaxToken(start, i, SyntaxTokenType.NUMBER)
                }
                else -> i++
            }
        }
        return tokens
    }

    private fun tokenizeC(text: String): List<SyntaxToken> {
        val tokens = mutableListOf<SyntaxToken>()
        val n = text.length
        var i = 0
        var lineStart = true

        while (i < n) {
            val ch = text[i]

            if (ch == '\n') {
                lineStart = true
                i++
                continue
            }

            if (lineStart && (ch == ' ' || ch == '\t' || ch == '\r')) {
                i++
                continue
            }

            // Preprocessor directive at beginning of line
            if (lineStart && ch == '#') {
                val start = i
                while (i < n && text[i] != '\n') {
                    if (text[i] == '\\' && i + 1 < n && text[i + 1] == '\n') {
                        i += 2
                    } else {
                        i++
                    }
                }
                tokens += SyntaxToken(start, i, SyntaxTokenType.PREPROCESSOR)
                lineStart = false
                continue
            }

            lineStart = false

            // Line comment
            if (ch == '/' && i + 1 < n && text[i + 1] == '/') {
                val start = i
                i += 2
                while (i < n && text[i] != '\n') i++
                tokens += SyntaxToken(start, i, SyntaxTokenType.COMMENT)
                continue
            }

            // Block comment
            if (ch == '/' && i + 1 < n && text[i + 1] == '*') {
                val start = i
                i += 2
                while (i + 1 < n && !(text[i] == '*' && text[i + 1] == '/')) {
                    i++
                }
                i = if (i + 1 < n) i + 2 else n
                tokens += SyntaxToken(start, i, SyntaxTokenType.COMMENT)
                continue
            }

            // String literal
            if (ch == '"') {
                val start = i++
                while (i < n) {
                    if (text[i] == '\\' && i + 1 < n) {
                        i += 2
                    } else if (text[i] == '"') {
                        i++
                        break
                    } else if (text[i] == '\n') {
                        break
                    } else {
                        i++
                    }
                }
                tokens += SyntaxToken(start, i, SyntaxTokenType.STRING)
                continue
            }

            // Char literal
            if (ch == '\'') {
                val start = i++
                while (i < n) {
                    if (text[i] == '\\' && i + 1 < n) {
                        i += 2
                    } else if (text[i] == '\'') {
                        i++
                        break
                    } else if (text[i] == '\n') {
                        break
                    } else {
                        i++
                    }
                }
                tokens += SyntaxToken(start, i, SyntaxTokenType.CHAR)
                continue
            }

            // Number literal
            if (ch.isDigit()) {
                val start = i++
                while (i < n && (text[i].isLetterOrDigit() || text[i] == '.' || text[i] == '_')) {
                    i++
                }
                tokens += SyntaxToken(start, i, SyntaxTokenType.NUMBER)
                continue
            }

            // Identifier / keyword / type / function call
            if (ch.isLetter() || ch == '_') {
                val start = i++
                while (i < n && (text[i].isLetterOrDigit() || text[i] == '_')) {
                    i++
                }
                val word = text.substring(start, i)
                var lookahead = i
                while (lookahead < n && text[lookahead] == ' ') lookahead++
                val type = when {
                    word in cKeywords -> SyntaxTokenType.KEYWORD
                    word in cTypes -> SyntaxTokenType.TYPE
                    lookahead < n && text[lookahead] == '(' -> SyntaxTokenType.FUNCTION
                    else -> SyntaxTokenType.PLAIN
                }
                if (type != SyntaxTokenType.PLAIN) {
                    tokens += SyntaxToken(start, i, type)
                }
                continue
            }

            i++
        }

        return tokens
    }

    fun highlight(text: String, fileNameOrExt: String, colors: SyntaxColors): AnnotatedString {
        val tokens = tokenize(text, fileNameOrExt)
        return buildAnnotatedString {
            append(text)
            for (token in tokens) {
                val style = when (token.type) {
                    SyntaxTokenType.KEYWORD -> SpanStyle(color = colors.keyword, fontWeight = FontWeight.SemiBold)
                    SyntaxTokenType.TYPE -> SpanStyle(color = colors.type)
                    SyntaxTokenType.PREPROCESSOR -> SpanStyle(color = colors.preprocessor, fontWeight = FontWeight.Medium)
                    SyntaxTokenType.STRING -> SpanStyle(color = colors.string)
                    SyntaxTokenType.CHAR -> SpanStyle(color = colors.charLiteral)
                    SyntaxTokenType.COMMENT -> SpanStyle(color = colors.comment, fontStyle = FontStyle.Italic)
                    SyntaxTokenType.NUMBER -> SpanStyle(color = colors.number)
                    SyntaxTokenType.FUNCTION -> SpanStyle(color = colors.function)
                    SyntaxTokenType.OPERATOR -> SpanStyle(color = colors.operator)
                    SyntaxTokenType.PLAIN -> null
                }
                if (style != null && token.start < token.end && token.end <= text.length) {
                    addStyle(style, token.start, token.end)
                }
            }
        }
    }
}

class SyntaxVisualTransformation(
    private val fileNameOrExt: String,
    private val colors: SyntaxColors,
) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val highlighted = CSyntaxHighlighter.highlight(text.text, fileNameOrExt, colors)
        return TransformedText(highlighted, OffsetMapping.Identity)
    }
}
