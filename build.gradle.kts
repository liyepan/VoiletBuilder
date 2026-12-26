plugins {
    kotlin("jvm") version "2.1.0"
    kotlin("plugin.serialization") version "2.1.0"
    id("org.jetbrains.kotlin.plugin.compose") version "2.1.0"
    id("org.jetbrains.compose") version "1.7.3"
}

group = "com.voilet.builder"
version = "0.2.0"

kotlin {
    jvmToolchain(21)
}

dependencies {
    implementation(compose.desktop.currentOs)
    implementation(compose.material3)
    implementation(compose.materialIconsExtended)
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.9.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-swing:1.9.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")

    testImplementation(kotlin("test"))
    testImplementation("org.junit.jupiter:junit-jupiter:5.11.3")
}

tasks.test {
    useJUnitPlatform()
}

compose.desktop {
    application {
        mainClass = "com.voilet.builder.MainKt"

        nativeDistributions {
            packageName = "voiletbuilder"
            packageVersion = "1.0.0"
            description = "VoiletBuilder - C Language IDE built with Kotlin & JetBrains Compose Multiplatform"
            vendor = "liyepan"

            modules(
                "java.desktop",
                "java.logging",
                "java.naming",
                "java.management",
                "jdk.unsupported"
            )

            linux {
                iconFile.set(project.file("packaging/voiletbuilder.png"))
                menuGroup = "Development;IDE"
                appCategory = "Development"
            }

            windows {
                iconFile.set(project.file("packaging/voiletbuilder.ico"))
                menuGroup = "VoiletBuilder"
                shortcut = true
                dirChooser = true
            }
        }
    }
}
