plugins {
    id("com.android.application") version "9.5.3"
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
}

android {
    namespace = "mosaic.demo"
    compileSdk = 37
    ndkVersion = "28.2.13676358"
    defaultConfig {
        applicationId = "mosaic.demo"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "1"
        ndk { abiFilters += "arm64-v8a" }
    }
    buildTypes {
        release {
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    androidResources {
        noCompress += listOf("pmtiles", "ttf", "otf", "ttc", "glb")
    }
}

dependencies {
    implementation("mosaic:mosaic")
}

abstract class DemoAssets : DefaultTask() {
    @get:Internal
    abstract val root: DirectoryProperty

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @get:Inject
    abstract val files: FileSystemOperations

    init {
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun copy() {
        val root = root.get()
        val world = root.file("tools/viewer/tiles/world.pmtiles").asFile
        val rome = root.file("tools/viewer/tiles/rome.pmtiles").asFile
        val venues = root.dir("tools/venues/out").asFile
        val look = root.dir("examples/look").asFile
        val needed = listOf(world, rome, venues.resolve("venues.json"), venues.resolve("images"), venues.resolve("pictures"), look.resolve("style.toml"), look.resolve("fonts"), look.resolve("models"))
        needed.firstOrNull { !it.exists() }?.let { throw GradleException("demoAssets: ${it.path} is missing") }
        files.sync {
            into(output)
            from(world, rome)
            from(venues) { into("venues") }
            from(look) { into("look") }
        }
    }
}

val demoAssets = tasks.register<DemoAssets>("demoAssets") {
    root = layout.projectDirectory.dir("../../..")
    output = layout.buildDirectory.dir("demoAssets")
}

androidComponents {
    beforeVariants { it.enable = it.buildType == "release" }
    onVariants { it.sources.assets?.addGeneratedSourceDirectory(demoAssets, DemoAssets::output) }
}
