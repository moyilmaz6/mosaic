import javax.inject.Inject

plugins {
    id("com.android.library") version "9.5.3"
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
}

group = "mosaic"

val minApiLevel = 29
val wantedAbis = providers.gradleProperty("mosaic.abis").getOrElse("arm64-v8a").split(",").map(String::trim).filter(String::isNotEmpty)

base {
    archivesName = "mosaic-$version"
}

android {
    namespace = "mosaic"
    compileSdk = 37
    defaultConfig {
        minSdk = minApiLevel
        ndk { abiFilters += wantedAbis }
    }
}

abstract class CargoBuild : DefaultTask() {
    @get:Internal
    abstract val root: DirectoryProperty

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val minApi: Property<Int>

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
        val bin = hostBin(ndk.get().asFile)
        files.delete { delete(output) }
        for (abi in abis.get()) {
            val (target, clang) = TARGETS[abi] ?: throw GradleException("mosaic.abis: $abi is not one of ${TARGETS.keys}")
            val key = target.uppercase().replace('-', '_')
            exec.exec {
                workingDir = root.get().asFile
                commandLine("cargo", "build", "--release", "-p", "mosaic_android", "--target", target)
                environment("CARGO_TARGET_${key}_LINKER", bin.resolve("$clang${minApi.get()}-clang").path)
                environment("CARGO_TARGET_${key}_RUSTFLAGS", "-C link-arg=-Wl,-z,max-page-size=16384")
            }
            files.copy {
                from(root.get().file("target/$target/release/libmosaic_android.so"))
                into(output.get().dir(abi))
            }
        }
    }

    private fun hostBin(ndk: File): File {
        val prebuilt = ndk.resolve("toolchains/llvm/prebuilt")
        val name = System.getProperty("os.name").lowercase()
        val os = when {
            name.startsWith("mac") -> "darwin"
            name.startsWith("linux") -> "linux"
            else -> throw GradleException("cargoBuild runs on macOS or Linux, not $name")
        }
        val arch = when (val a = System.getProperty("os.arch")) {
            "aarch64" -> "arm64"
            "amd64" -> "x86_64"
            else -> a
        }
        val hosts = prebuilt.listFiles().orEmpty().filter { it.isDirectory && it.name.startsWith("$os-") }
        val host = hosts.firstOrNull { it.name == "$os-$arch" } ?: hosts.singleOrNull()
            ?: throw GradleException("$prebuilt has no single $os toolchain: ${hosts.map { it.name }}")
        return host.resolve("bin")
    }

    private companion object {
        val TARGETS = mapOf(
            "arm64-v8a" to ("aarch64-linux-android" to "aarch64-linux-android"),
            "armeabi-v7a" to ("armv7-linux-androideabi" to "armv7a-linux-androideabi"),
            "x86_64" to ("x86_64-linux-android" to "x86_64-linux-android"),
            "x86" to ("i686-linux-android" to "i686-linux-android"),
        )
    }
}

val cargoBuild = tasks.register<CargoBuild>("cargoBuild") {
    root = layout.projectDirectory.dir("../..")
    ndk = androidComponents.sdkComponents.ndkDirectory
    abis = wantedAbis
    minApi = minApiLevel
    output = layout.buildDirectory.dir("cargo")
}

androidComponents {
    finalizeDsl { android ->
        android.ndkVersion = providers.gradleProperty("mosaic.ndk").orNull ?: newestNdk(sdkComponents.sdkDirectory.get().asFile)
    }
    beforeVariants { it.enable = it.buildType == "release" }
    onVariants { it.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoBuild::output) }
}

fun newestNdk(sdk: File): String {
    val installed = sdk.resolve("ndk").listFiles().orEmpty().filter { it.resolve("source.properties").isFile }.map { it.name }
    return installed.maxWithOrNull(::compareVersions)
        ?: throw GradleException("no NDK is installed in ${sdk.resolve("ndk")}")
}

fun compareVersions(a: String, b: String): Int {
    val x = a.split('.').map { it.toIntOrNull() ?: 0 }
    val y = b.split('.').map { it.toIntOrNull() ?: 0 }
    return x.zip(y).map { (p, q) -> p.compareTo(q) }.firstOrNull { it != 0 } ?: x.size.compareTo(y.size)
}
