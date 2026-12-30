import java.util.Properties

plugins {
    id("com.android.application") version "8.13.2"
    id("org.jetbrains.kotlin.android") version "2.2.20"
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.20"
}

val localSigning = Properties().apply {
    val file = rootProject.file("keystore.properties")
    if (file.exists()) file.inputStream().use { load(it) }
}
val envStoreFile = providers.environmentVariable("MUGI_KEYSTORE_FILE").orNull
val envStorePassword = providers.environmentVariable("MUGI_KEYSTORE_PASSWORD").orNull
val envKeyAlias = providers.environmentVariable("MUGI_KEY_ALIAS").orNull
val envKeyPassword = providers.environmentVariable("MUGI_KEY_PASSWORD").orNull
val hasReleaseSigning = envStoreFile != null || localSigning.getProperty("storeFile") != null

android {
    namespace = "dev.mugi.browser"
    compileSdk = 36
    defaultConfig {
        applicationId = "dev.mugi.browser"
        minSdk = 29
        targetSdk = 36
        // versionCode rule: major*10000 + minor*100 + patch (CI enforces this for android-vX.Y.Z)
        versionCode = 102
        versionName = "0.1.2"
    }
    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = file(envStoreFile ?: localSigning.getProperty("storeFile"))
                storePassword = envStorePassword ?: localSigning.getProperty("storePassword")
                keyAlias = envKeyAlias ?: localSigning.getProperty("keyAlias")
                keyPassword = envKeyPassword ?: localSigning.getProperty("keyPassword")
            }
        }
    }
    buildTypes {
        debug {
            // Keep dev builds installable alongside a signed release without signature conflicts.
            if (!providers.gradleProperty("mugiSmoke").isPresent) {
                applicationIdSuffix = ".debug"
            }
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    // Optional offline WebView checks, with their own data directory and launcher.
    if (providers.gradleProperty("mugiSmoke").isPresent) {
        buildTypes.create("smoke") {
            initWith(buildTypes.getByName("debug"))
            applicationIdSuffix = ".smoke"
            matchingFallbacks.add("debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin { jvmToolchain(17) }

dependencies {
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    implementation("com.google.zxing:core:3.5.3")
    implementation("com.caverock:androidsvg-aar:1.4")
    implementation("androidx.webkit:webkit:1.12.1")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("com.google.code.gson:gson:2.11.0")
    implementation(platform("androidx.compose:compose-bom:2025.10.01"))
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.4")
    implementation("androidx.lifecycle:lifecycle-viewmodel:2.9.4")
    testImplementation("junit:junit:4.13.2")
}
