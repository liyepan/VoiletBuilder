package com.voilet.builder.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

@Immutable
data class SyntaxColors(
    val keyword: Color,
    val type: Color,
    val preprocessor: Color,
    val string: Color,
    val charLiteral: Color,
    val comment: Color,
    val number: Color,
    val function: Color,
    val operator: Color,
    val plain: Color,
)

@Immutable
data class IdeColors(
    val editorBackground: Color,
    val gutterBackground: Color,
    val gutterText: Color,
    val activeLineBackground: Color,
    val debugLineBackground: Color,
    val breakpointColor: Color,
    val errorColor: Color,
    val warningColor: Color,
    val infoColor: Color,
    val successColor: Color,
    val dividerColor: Color,
    val terminalBackground: Color,
    val terminalText: Color,
    val syntax: SyntaxColors,
)

val VoiletDarkColorScheme = darkColorScheme(
    primary = Color(0xFFD0BCFF),
    onPrimary = Color(0xFF381E72),
    primaryContainer = Color(0xFF4F378B),
    onPrimaryContainer = Color(0xFFEADDFF),
    secondary = Color(0xFFCCC2DC),
    onSecondary = Color(0xFF332D41),
    secondaryContainer = Color(0xFF4A4458),
    onSecondaryContainer = Color(0xFFE8DEF8),
    tertiary = Color(0xFFEFB8C8),
    onTertiary = Color(0xFF492532),
    tertiaryContainer = Color(0xFF633B48),
    onTertiaryContainer = Color(0xFFFFD8E4),
    error = Color(0xFFF2B8B5),
    onError = Color(0xFF601410),
    errorContainer = Color(0xFF8C1D18),
    onErrorContainer = Color(0xFFF9DEDC),
    background = Color(0xFF141218),
    onBackground = Color(0xFFE6E0E9),
    surface = Color(0xFF141218),
    onSurface = Color(0xFFE6E0E9),
    surfaceVariant = Color(0xFF49454F),
    onSurfaceVariant = Color(0xFFCAC4D0),
    outline = Color(0xFF938F99),
    outlineVariant = Color(0xFF3B3744),
    surfaceContainerLowest = Color(0xFF0F0D13),
    surfaceContainerLow = Color(0xFF1D1B20),
    surfaceContainer = Color(0xFF211F26),
    surfaceContainerHigh = Color(0xFF2B2930),
    surfaceContainerHighest = Color(0xFF36343B),
)

val VoiletLightColorScheme = lightColorScheme(
    primary = Color(0xFF6750A4),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFEADDFF),
    onPrimaryContainer = Color(0xFF21005D),
    secondary = Color(0xFF625B71),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFE8DEF8),
    onSecondaryContainer = Color(0xFF1D192B),
    tertiary = Color(0xFF7D5260),
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFFFD8E4),
    onTertiaryContainer = Color(0xFF31111D),
    error = Color(0xFFB3261E),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFF9DEDC),
    onErrorContainer = Color(0xFF410E0B),
    background = Color(0xFFFEF7FF),
    onBackground = Color(0xFF1D1B20),
    surface = Color(0xFFFEF7FF),
    onSurface = Color(0xFF1D1B20),
    surfaceVariant = Color(0xFFE7E0EC),
    onSurfaceVariant = Color(0xFF49454F),
    outline = Color(0xFF79747E),
    outlineVariant = Color(0xFFCAC4D0),
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFF7F2FA),
    surfaceContainer = Color(0xFFF3EDF7),
    surfaceContainerHigh = Color(0xFFECE6F0),
    surfaceContainerHighest = Color(0xFFE6E0E9),
)

val DarkIdeColors = IdeColors(
    editorBackground = Color(0xFF121117),
    gutterBackground = Color(0xFF18161F),
    gutterText = Color(0xFF7A748A),
    activeLineBackground = Color(0xFF221E2D),
    debugLineBackground = Color(0xFF3F3519),
    breakpointColor = Color(0xFFFF5A5F),
    errorColor = Color(0xFFFF6B6B),
    warningColor = Color(0xFFFFC145),
    infoColor = Color(0xFF64B5F6),
    successColor = Color(0xFF66BB6A),
    dividerColor = Color(0xFF2F2B3A),
    terminalBackground = Color(0xFF100E14),
    terminalText = Color(0xFFE0DCE8),
    syntax = SyntaxColors(
        keyword = Color(0xFFC792EA),
        type = Color(0xFF82AAFF),
        preprocessor = Color(0xFFF78C6C),
        string = Color(0xFFC3E88D),
        charLiteral = Color(0xFF89DDFF),
        comment = Color(0xFF6E6A7C),
        number = Color(0xFFFFCB6B),
        function = Color(0xFF80CBC4),
        operator = Color(0xFF89DDFF),
        plain = Color(0xFFE6E0E9),
    ),
)

val LightIdeColors = IdeColors(
    editorBackground = Color(0xFFFFFFFF),
    gutterBackground = Color(0xFFF5F1FA),
    gutterText = Color(0xFF888196),
    activeLineBackground = Color(0xFFF1EBFA),
    debugLineBackground = Color(0xFFFFF3C4),
    breakpointColor = Color(0xFFD32F2F),
    errorColor = Color(0xFFC62828),
    warningColor = Color(0xFFEF6C00),
    infoColor = Color(0xFF1565C0),
    successColor = Color(0xFF2E7D32),
    dividerColor = Color(0xFFDAD4E3),
    terminalBackground = Color(0xFF1A1820),
    terminalText = Color(0xFFE6E0E9),
    syntax = SyntaxColors(
        keyword = Color(0xFF7B1FA2),
        type = Color(0xFF1565C0),
        preprocessor = Color(0xFFD84315),
        string = Color(0xFF2E7D32),
        charLiteral = Color(0xFF00838F),
        comment = Color(0xFF7E788A),
        number = Color(0xFFB45309),
        function = Color(0xFF00695C),
        operator = Color(0xFF455A64),
        plain = Color(0xFF1D1B20),
    ),
)

val LocalIdeColors = staticCompositionLocalOf { DarkIdeColors }

val VoiletTypography = Typography(
    titleMedium = TextStyle(fontWeight = FontWeight.SemiBold, fontSize = 15.sp, lineHeight = 20.sp),
    titleSmall = TextStyle(fontWeight = FontWeight.SemiBold, fontSize = 13.sp, lineHeight = 18.sp),
    bodyMedium = TextStyle(fontWeight = FontWeight.Normal, fontSize = 13.sp, lineHeight = 18.sp),
    bodySmall = TextStyle(fontWeight = FontWeight.Normal, fontSize = 12.sp, lineHeight = 16.sp),
    labelLarge = TextStyle(fontWeight = FontWeight.Medium, fontSize = 13.sp, lineHeight = 18.sp),
    labelMedium = TextStyle(fontWeight = FontWeight.Medium, fontSize = 12.sp, lineHeight = 16.sp),
    labelSmall = TextStyle(fontWeight = FontWeight.Medium, fontSize = 11.sp, lineHeight = 14.sp),
)

val MonoFontFamily: FontFamily = FontFamily.Monospace

@Composable
fun VoiletTheme(
    darkTheme: Boolean,
    content: @Composable () -> Unit,
) {
    val colorScheme = if (darkTheme) VoiletDarkColorScheme else VoiletLightColorScheme
    val ideColors = if (darkTheme) DarkIdeColors else LightIdeColors
    CompositionLocalProvider(LocalIdeColors provides ideColors) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = VoiletTypography,
            content = content,
        )
    }
}
