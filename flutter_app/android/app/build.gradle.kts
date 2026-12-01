import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("kotlin-android")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Optional real release signing. The keystore and its passwords are never
// committed: they live in the git-ignored android/key.properties. When that
// file is absent the release build stays unsigned instead of borrowing the
// debug key.
val keystorePropertiesFile = rootProject.file("key.properties")
val keystoreProperties =
    Properties().apply {
        if (keystorePropertiesFile.exists()) {
            keystorePropertiesFile.inputStream().use { load(it) }
        }
    }
val hasReleaseSigning = keystorePropertiesFile.exists()

android {
    namespace = "software.nzds.voxsten"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "software.nzds.voxsten"
        minSdk = 24
        targetSdk = 36
        versionCode = flutter.versionCode
        versionName = flutter.versionName
        // Deliberately no ndk.abiFilters: debug keeps every ABI so the existing
        // x64 emulator can run it. The release ABI is chosen by the Flutter tool
        // (`--target-platform android-arm64`); the release native-readiness gate
        // below enforces it together with the staged ARM64 native libraries.
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = file(keystoreProperties.getProperty("storeFile"))
                storePassword = keystoreProperties.getProperty("storePassword")
                keyAlias = keystoreProperties.getProperty("keyAlias")
                keyPassword = keystoreProperties.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            // Never sign release with the debug key. Unsigned by default; signed
            // only when the ignored android/key.properties supplies real keys.
            signingConfig = signingConfigs.findByName("release")
        }
    }

    // Ship native libraries uncompressed and page-aligned so the .so is mapped
    // straight from the APK (no extraction, 16 KB page-size compatible).
    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}

dependencies {
    // Pure JVM unit tests for the import rules (src/test/...).
    testImplementation("junit:junit:4.13.2")
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

flutter {
    source = "../.."
}

// -----------------------------------------------------------------------------
// Release native-readiness gate (fail-closed).
//
// A release APK/AAB is only functional if the Rust FFI bridge
// (libgigaam_desktop_lib.so) and its dependencies (libonnxruntime.so and
// libc++_shared.so) are staged under jniLibs/arm64-v8a by the separate stage
// script (scripts/build_voxsten_android.ps1). Flutter's own packaging would
// still emit a "Flutter-only" APK without them, which launches and then crashes
// on the missing JNI symbol, so the release assemble/bundle tasks must verify
// their native inputs and refuse to build otherwise. Debug and unit tests are
// deliberately untouched.
//
// ARM64-only is enforced through Flutter's real Gradle contract: the Flutter
// tool passes -Ptarget-platform=android-arm64
// (FlutterPluginUtils.PROP_TARGET_PLATFORM == "target-platform"). When the
// property is absent Flutter falls back to
// DEFAULT_PLATFORMS = android-arm,android-arm64,android-x64, which is not
// ARM64-only, so an absent or non-exact value fails the gate as well.
// -----------------------------------------------------------------------------

val releaseNativeLibraries = listOf(
    "libgigaam_desktop_lib.so",
    "libonnxruntime.so",
    "libc++_shared.so",
)
val releaseNativeNotices = listOf(
    "NOTICE",
    "NOTICE.toolchain",
)
val releaseArm64JniDir = layout.projectDirectory.dir("src/main/jniLibs/arm64-v8a")
val releaseNoticeDir = layout.projectDirectory.dir("src/main/assets/ndk-notices")
val releaseTargetPlatform = providers.gradleProperty("target-platform")

val verifyReleaseNativeInputs = tasks.register("verifyReleaseNativeInputs") {
    group = "verification"
    description =
        "Fails release builds that are not ARM64-only or that lack the staged native bridge libraries or NDK notices."
    val targetPlatform = releaseTargetPlatform
    val jniDir = releaseArm64JniDir.asFile
    val requiredLibraries = releaseNativeLibraries.toList()
    val noticeDir = releaseNoticeDir.asFile
    val requiredNotices = releaseNativeNotices.toList()
    doLast {
        val requested = targetPlatform.orNull
            ?.split(",")
            ?.map { it.trim() }
            ?.filter { it.isNotEmpty() }
        if (requested != listOf("android-arm64")) {
            throw GradleException(
                "Release build must be ARM64-only via Flutter's " +
                    "-Ptarget-platform=android-arm64 contract (got: " +
                    "${requested?.joinToString(",") ?: "<unset>"}). " +
                    "Build with 'flutter build appbundle --release --target-platform android-arm64' " +
                    "(or 'flutter build apk')."
            )
        }
        val missing = requiredLibraries.filter { name ->
            val staged = jniDir.resolve(name)
            !staged.isFile || staged.length() <= 0L
        }
        if (missing.isNotEmpty()) {
            throw GradleException(
                "Release is missing staged ARM64 native libraries under " +
                    "$jniDir: ${missing.joinToString(", ")}. " +
                    "Run the Android stage script (scripts/build_voxsten_android.ps1) first; " +
                    "a Flutter-only APK/AAB is not a functional build."
            )
        }
        val missingNotices = requiredNotices.filter { name ->
            val staged = noticeDir.resolve(name)
            !staged.isFile || staged.length() <= 0L
        }
        if (missingNotices.isNotEmpty()) {
            throw GradleException(
                "Release is missing the staged Android NDK notices under " +
                    "$noticeDir: ${missingNotices.joinToString(", ")}. " +
                    "Run the Android stage script (scripts/build_voxsten_android.ps1) first; " +
                    "libc++_shared.so must ship with the NDK's own NOTICE and NOTICE.toolchain."
            )
        }
    }
}

// Hook the gate into the release variant only. `preReleaseBuild` runs before
// packaging, so neither assembleRelease nor bundleRelease can emit an artifact
// when the gate would fail. Debug/profile assemble and unit-test tasks stay
// untouched.
tasks.configureEach {
    if (name == "preReleaseBuild" || name == "assembleRelease" || name == "bundleRelease") {
        dependsOn(verifyReleaseNativeInputs)
    }
}
