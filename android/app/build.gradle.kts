import java.io.ByteArrayOutputStream
import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

// The Rust half of the app: the `procraft-core` crate (crates/core) in the ProCraft cargo
// workspace, one folder up.
val cargoWorkspaceDir: File = rootDir.parentFile
val rustAbis: List<String> =
    providers.gradleProperty("procraft.abis").getOrElse("arm64-v8a,x86_64").split(',').map { it.trim() }.filter { it.isNotEmpty() }
val minApi = 26

// The app's version: gradle.properties' procraft.version, or the version tag's when the release
// workflow builds a release. The version code follows from it (0.0.1-beta → 101, 0.0.1-beta.2 →
// 102, 0.0.1 → 199, 0.1.0-beta → 10001), so a pre-release comes before its release and every
// release before the next version's pre-releases; times ten plus the ABI of a one-ABI build
// (armeabi-v7a 1, arm64-v8a 2, x86_64 3; 0 for several), so each APK of a release has its own code.
val appVersion: String = providers.gradleProperty("procraft.version").get()
val appVersionCode: Int = run {
    val m = requireNotNull(Regex("""(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z-]+?(\.(\d+))?)?""").matchEntire(appVersion)) {
        "procraft.version $appVersion is not a version like 1.2.3, 1.2.3-beta or 1.2.3-beta.4"
    }
    val (major, minor, patch) = m.groupValues.subList(1, 4).map { it.toInt() }
    val pre = if (m.groupValues[4].isEmpty()) null else m.groupValues[6].toIntOrNull() ?: 1
    require(minor < 100 && patch < 100 && (pre ?: 1) in 1..98) {
        "procraft.version $appVersion: minor and patch must be under 100, and a pre-release's number 1 to 98"
    }
    val base = ((major * 100 + minor) * 100 + patch) * 100 + (pre ?: 99)
    providers.gradleProperty("procraft.versionCode").orNull?.let { listed ->
        require(listed.trim().toIntOrNull() == base) {
            "gradle.properties: procraft.versionCode=$listed, but version $appVersion's is $base (set both before tagging)"
        }
    }
    val abi = when (rustAbis.singleOrNull()) {
        "armeabi-v7a" -> 1
        "arm64-v8a" -> 2
        "x86_64" -> 3
        else -> 0
    }
    base * 10 + abi
}

// The release key, when the build is given one (the release workflow passes it from the
// repository's secrets). Without one a release build is signed with the debug key: it installs,
// but it can't update a published release; or, with -Pprocraft.unsigned=true, not signed at all.
val releaseKeystore: String? = providers.environmentVariable("PROCRAFT_KEYSTORE").orNull
val unsignedRelease: Boolean = providers.gradleProperty("procraft.unsigned").orNull == "true"

/** rustup's `cargo` (Android Studio may not see rustup's PATH), else `cargo` from PATH; `CARGO` overrides. */
val cargoExecutable: String = run {
    val exe = if (System.getProperty("os.name").lowercase().startsWith("windows")) "cargo.exe" else "cargo"
    val rustup = File(System.getProperty("user.home"), ".cargo/bin/$exe")
    providers.environmentVariable("CARGO").orNull ?: if (rustup.isFile) rustup.absolutePath else exe
}

/** Builds `libprocraft_core.so` (release profile) for each ABI with cargo-ndk. */
abstract class CargoNdkBuild : DefaultTask() {
    @get:Inject abstract val execOperations: ExecOperations
    @get:Input abstract val cargo: Property<String>
    @get:Input abstract val workspaceDir: Property<String>
    @get:Input abstract val ndkDir: Property<String>
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val apiLevel: Property<Int>
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val targets = abis.get().flatMap { listOf("-t", it) }
        val out = outputDir.get().asFile.absolutePath
        // the library mustn't hold the paths it was built in (panic locations name source files);
        // the standard library's source goes under the name rustc gives it without the rust-src
        // component (/rustc/<commit>/), as with it installed rustc names the local copy instead
        val cargoHome = System.getenv("CARGO_HOME")?.takeIf { it.isNotBlank() } ?: File(System.getProperty("user.home"), ".cargo").absolutePath
        val commit = rustc("-vV").lineSequence().first { it.startsWith("commit-hash:") }.substringAfter(':').trim()
        val stdSource = File(rustc("--print", "sysroot"), "lib/rustlib/src/rust").absolutePath
        val remap = listOf(
            "--remap-path-prefix=${File(workspaceDir.get()).absolutePath}=/procraft",
            "--remap-path-prefix=$cargoHome=/cargo",
            "--remap-path-prefix=$stdSource=/rustc/$commit/",
        )
        execOperations.exec {
            workingDir(workspaceDir.get())
            environment("ANDROID_NDK_HOME", ndkDir.get())
            environment("CARGO_ENCODED_RUSTFLAGS", remap.joinToString("\u001f"))
            // never incremental: it splits the code differently, and the library would differ from a release's
            environment("CARGO_INCREMENTAL", "0")
            // from Cargo.lock as it is: a build of the same commit elsewhere (F-Droid's) comes out the same
            commandLine(
                listOf(cargo.get(), "ndk") + targets +
                    listOf("--platform", apiLevel.get().toString(), "-o", out, "build", "--release", "--locked", "-p", "procraft-core", "--lib"),
            )
        }
        // only the app's library ships (cargo-ndk copies any other shared library cargo left)
        File(out).walk().filter { it.isFile && it.name != "libprocraft_core.so" }.forEach { it.delete() }
    }

    /** What `rustc` prints for `args`, run where cargo runs it (the same toolchain). */
    private fun rustc(vararg args: String): String {
        val cargoFile = File(cargo.get())
        val rustc = if (cargoFile.isAbsolute) cargoFile.resolveSibling(cargoFile.name.replace("cargo", "rustc")).path else "rustc"
        val printed = ByteArrayOutputStream()
        execOperations.exec {
            workingDir(workspaceDir.get())
            commandLine(listOf(rustc) + args)
            standardOutput = printed
        }
        return printed.toString().trim()
    }
}

/** Generates the Kotlin bindings from the library cargo built (UniFFI library mode). */
abstract class UniffiBindgen : DefaultTask() {
    @get:Inject abstract val execOperations: ExecOperations
    @get:Input abstract val cargo: Property<String>
    @get:Input abstract val workspaceDir: Property<String>
    @get:InputFile @get:PathSensitive(PathSensitivity.NONE) abstract val library: RegularFileProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        execOperations.exec {
            workingDir(workspaceDir.get())
            commandLine(
                cargo.get(), "run", "--quiet", "--locked", "-p", "procraft-bindgen", "--",
                "generate", library.get().asFile.absolutePath, "--language", "kotlin", "--out-dir", out.absolutePath, "--no-format",
            )
        }
    }
}

android {
    namespace = "io.github.artcraftandroid.procraft"
    compileSdk = 37
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "io.github.artcraftandroid.procraft"
        minSdk = minApi
        targetSdk = 36
        versionCode = appVersionCode
        versionName = appVersion
        ndk { abiFilters.addAll(rustAbis) }
    }

    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = providers.environmentVariable("PROCRAFT_KEYSTORE_PASSWORD").orNull
                keyAlias = providers.environmentVariable("PROCRAFT_KEY_ALIAS").orNull
                keyPassword = providers.environmentVariable("PROCRAFT_KEY_PASSWORD").orNull
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (unsignedRelease) null else signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
            vcsInfo { include = false }
        }
    }
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
    }
}

abstract class LocalizedResources : DefaultTask() {
    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun writeResources() {
        writeWidgetStrings("ar", "آخر عمل فني", "يفتح ProCraft على آخر عمل فني عدّلته.")
        writeWidgetStrings(
            "bn",
            "সাম্প্রতিক শিল্পকর্ম",
            "শেষ যে শিল্পকর্মে কাজ করেছিলেন, ProCraft সেটি খুলবে।"
        )
        writeWidgetStrings(
            "pt-rBR",
            "Arte recente",
            "Abre o ProCraft na última arte em que você trabalhou."
        )
        writeWidgetStrings("de", "Letztes Bild", "Öffnet das zuletzt bearbeitete Bild in ProCraft.")
        writeWidgetStrings("es", "Última obra", "Abre en ProCraft la última obra que editaste.")
        for (qualifier in listOf("tl", "b+fil")) {
            writeWidgetStrings(qualifier, "Huling gawa", "Binubuksan sa ProCraft ang huling gawang in-edit mo.")
        }
        writeWidgetStrings(
            "fr",
            "Dernière création",
            "Ouvre dans ProCraft la dernière création sur laquelle vous avez travaillé."
        )
        writeWidgetStrings("hi", "पिछली कलाकृति", "ProCraft में पिछली बार संपादित की गई कलाकृति खोलता है।")
        // Older Android versions look for Indonesian resources under "in".
        for (qualifier in listOf("in", "b+id")) {
            writeWidgetStrings(qualifier, "Karya terakhir", "Membuka karya yang terakhir Anda kerjakan di ProCraft.")
        }
        writeWidgetStrings("it", "Ultima opera", "Apre in ProCraft l\\'ultima opera su cui hai lavorato.")
        writeWidgetStrings("ja", "最近の作品", "ProCraftで最後に編集した作品を開きます。")
        writeWidgetStrings("ko", "최근 작품", "ProCraft에서 마지막으로 편집한 작품을 엽니다.")
        writeWidgetStrings("mr", "शेवटची कलाकृती", "ProCraft मध्ये तुम्ही शेवटी संपादित केलेली कलाकृती उघडते.")
        writeWidgetStrings("ms", "Karya terakhir", "Membuka karya yang kali terakhir anda sunting dalam ProCraft.")
        writeWidgetStrings("b+pa+Guru", "ਆਖਰੀ ਰਚਨਾ", "ProCraft ਵਿੱਚ ਪਿਛਲੀ ਵਾਰ ਸੋਧੀ ਰਚਨਾ ਖੋਲ੍ਹਦਾ ਹੈ।")
        writeWidgetStrings("pl", "Ostatnia praca", "Otwiera ostatnią edytowaną pracę w ProCraft.")
        writeWidgetStrings("ru", "Последняя работа", "Открывает в ProCraft работу, которую вы редактировали последней.")
        writeWidgetStrings("sw", "Mchoro wa mwisho", "Hufungua ProCraft kwenye mchoro uliohariri mara ya mwisho.")
        writeWidgetStrings("ta", "அண்மைய படைப்பு", "ProCraft இல் கடைசியாகத் திருத்திய படைப்பைத் திறக்கும்.")
        writeWidgetStrings("te", "ఇటీవలి చిత్రం", "మీరు చివరిగా సవరించిన చిత్రాన్ని ProCraftలో తెరుస్తుంది.")
        writeWidgetStrings("th", "ผลงานล่าสุด", "เปิดผลงานที่คุณแก้ไขล่าสุดใน ProCraft")
        writeWidgetStrings("tr", "Son çalışma", "ProCraft son düzenlediğiniz çalışmayı açar.")
        writeWidgetStrings("uk", "Остання робота", "Відкриває в ProCraft роботу, яку ви редагували останньою.")
        writeWidgetStrings("ur", "حالیہ فن پارہ", "ProCraft میں وہ فن پارہ کھولتا ہے جس پر آپ نے آخری بار کام کیا تھا۔")
        writeWidgetStrings("vi", "Tác phẩm gần đây", "Mở tác phẩm bạn chỉnh sửa gần nhất trong ProCraft.")
        writeWidgetStrings("b+zh+Hans", "最近的作品", "打开 ProCraft 中上次编辑的作品。")
        writeWidgetStrings("b+zh+Hant", "最近的作品", "在 ProCraft 中開啟上次編輯的作品。")
        val locales = outputDir.file("xml/procraft_locales.xml").get().asFile
        locales.parentFile.mkdirs()
        locales.writeText(
            """
            <?xml version="1.0" encoding="utf-8"?>
            <locale-config xmlns:android="http://schemas.android.com/apk/res/android">
                <locale android:name="en" />
                <locale android:name="ar" />
                <locale android:name="bn" />
                <locale android:name="de" />
                <locale android:name="es" />
                <locale android:name="es-419" />
                <locale android:name="es-ES" />
                <locale android:name="fil" />
                <locale android:name="fr" />
                <locale android:name="hi" />
                <locale android:name="id" />
                <locale android:name="it" />
                <locale android:name="ja" />
                <locale android:name="ko" />
                <locale android:name="mr" />
                <locale android:name="ms" />
                <locale android:name="pa-Guru" />
                <locale android:name="pl" />
                <locale android:name="pt-BR" />
                <locale android:name="ru" />
                <locale android:name="sw" />
                <locale android:name="ta" />
                <locale android:name="te" />
                <locale android:name="th" />
                <locale android:name="tr" />
                <locale android:name="uk" />
                <locale android:name="ur" />
                <locale android:name="vi" />
                <locale android:name="zh-Hans" />
                <locale android:name="zh-Hant" />
            </locale-config>
            """.trimIndent() + "\n"
        )
    }

    private fun writeWidgetStrings(qualifier: String, name: String, description: String) {
        val strings = outputDir.file("values-$qualifier/strings.xml").get().asFile
        strings.parentFile.mkdirs()
        strings.writeText(
            """
            <?xml version="1.0" encoding="utf-8"?>
            <resources>
                <string name="app_name">ProCraft</string>
                <string name="widget_recent_name">$name</string>
                <string name="widget_recent_description">$description</string>
            </resources>
            """.trimIndent() + "\n"
        )
    }
}

androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar { it.uppercase() }
        val cargoBuild = tasks.register<CargoNdkBuild>("cargoBuild$name") {
            group = "rust"
            description = "Builds libprocraft_core.so for $rustAbis"
            cargo.set(cargoExecutable)
            workspaceDir.set(cargoWorkspaceDir.absolutePath)
            ndkDir.set(androidComponents.sdkComponents.ndkDirectory.map { it.asFile.absolutePath })
            abis.set(rustAbis)
            apiLevel.set(minApi)
            // cargo knows what changed
            outputs.upToDateWhen { false }
        }
        val bindgen = tasks.register<UniffiBindgen>("uniffiBindgen$name") {
            group = "rust"
            description = "Generates the Kotlin bindings of libprocraft_core.so"
            cargo.set(cargoExecutable)
            workspaceDir.set(cargoWorkspaceDir.absolutePath)
            library.set(cargoBuild.flatMap { it.outputDir.file("${rustAbis.first()}/libprocraft_core.so") })
        }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoNdkBuild::outputDir)
        variant.sources.java?.addGeneratedSourceDirectory(bindgen, UniffiBindgen::outputDir)
        val localized = tasks.register<LocalizedResources>("localizedResources$name")
        variant.sources.res?.addGeneratedSourceDirectory(localized, LocalizedResources::outputDir)
    }
}

tasks.configureEach {
    if (name.contains("ArtProfile")) enabled = false
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.input.motionprediction)
    implementation(libs.jna) { artifact { type = "aar" } }
    testImplementation(libs.junit)
}
