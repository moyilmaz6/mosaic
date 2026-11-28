import javax.inject.Inject

plugins {
    id("com.android.library") version "9.5.3"
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
}

group = "mosaic"

android {
    namespace = "mosaic"
    compileSdk = 36
    ndkVersion = "28.2.13676358"
    defaultConfig {
        minSdk = 29
        ndk { abiFilters += "arm64-v8a" }
    }
}

// Builds the Rust library with cargo, which decides what to rebuild, and lays it out for jniLibs.
abstract class CargoBuild : DefaultTask() {
    @get:Internal
    abstract val root: DirectoryProperty

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    @get:Inject
    abstract val files: FileSystemOperations

    init {
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun build() {
        val bin = ndk.get().dir("toolchains/llvm/prebuilt/darwin-x86_64/bin")
        exec.exec {
            workingDir = root.get().asFile
            commandLine("cargo", "build", "--release", "-p", "mosaic_android", "--target", "aarch64-linux-android")
            environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", bin.file("aarch64-linux-android29-clang").asFile.path)
            environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS", "-C link-arg=-Wl,-z,max-page-size=16384")
        }
        files.sync {
            from(root.get().file("target/aarch64-linux-android/release/libmosaic_android.so"))
            into(output.get().dir("arm64-v8a"))
        }
    }
}

val cargoBuild = tasks.register<CargoBuild>("cargoBuild") {
    root = layout.projectDirectory.dir("../..")
    ndk = androidComponents.sdkComponents.ndkDirectory
    output = layout.buildDirectory.dir("cargo")
}

androidComponents {
    beforeVariants { it.enable = it.buildType == "release" }
    onVariants { it.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoBuild::output) }
}
