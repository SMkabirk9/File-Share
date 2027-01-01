plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }
android {
    namespace = "com.filezy.app"
    compileSdk = 36
    defaultConfig { applicationId = "com.filezy.app"; minSdk = 26; targetSdk = 36; versionCode = 1; versionName = "1.0.0"
        // The emulator used by the tests is x86; real phones are arm.
        ndk { abiFilters += (System.getenv("FILEZY_ABI") ?: "arm64-v8a,armeabi-v7a").split(",") } }
    packaging { jniLibs { useLegacyPackaging = true } }
    signingConfigs {
        // The key is never in this repository. Without it the build is signed for testing only.
        System.getenv("FILEZY_KEYSTORE")?.let { f -> create("own") { storeFile = file(f); storePassword = System.getenv("FILEZY_KEYPASS"); keyAlias = "filezy"; keyPassword = System.getenv("FILEZY_KEYPASS") } }
    }
    buildTypes { release { isMinifyEnabled = true; isShrinkResources = true; proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard.pro"); signingConfig = signingConfigs.findByName("own") ?: signingConfigs.getByName("debug") } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }
}
dependencies { implementation("androidx.activity:activity-ktx:1.10.1"); implementation("androidx.core:core-ktx:1.16.0") }
