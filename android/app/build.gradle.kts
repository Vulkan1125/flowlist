plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

val buildRustCore by tasks.registering(Exec::class) {
    workingDir(rootProject.projectDir)
    commandLine("sh", "scripts/build-core.sh")
    outputs.upToDateWhen { false }
}

tasks.named("preBuild") {
    dependsOn(buildRustCore)
}

android {
    namespace = "dev.flowlist.android"
    compileSdk = 36
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "dev.flowlist.android"
        minSdk = 26
        targetSdk = 36
        versionCode = 80
        versionName = "0.16.0"

        ndk {
            // The Rust core ships for 64-bit arm64 phones and the x86_64
            // emulator; do not package unused 32-bit dependency slices.
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    val releaseStore = System.getenv("FLOWLIST_ANDROID_STORE")
    signingConfigs {
        if (releaseStore != null) {
            create("release") {
                storeFile = file(releaseStore)
                storePassword = System.getenv("FLOWLIST_ANDROID_PASSWORD")
                keyAlias = System.getenv("FLOWLIST_ANDROID_ALIAS") ?: "flowlist"
                keyPassword = System.getenv("FLOWLIST_ANDROID_PASSWORD")
            }
        }
    }

    flavorDimensions += "distribution"
    productFlavors {
        create("sideload") {
            dimension = "distribution"
            // Sideloaded builds keep arrival reminders (background location + geofences).
            buildConfigField("boolean", "ARRIVAL_REMINDERS", "true")
        }
        create("play") {
            dimension = "distribution"
            // Play builds omit ACCESS_BACKGROUND_LOCATION and geofence registration;
            // Nearby foreground distances still work.
            buildConfigField("boolean", "ARRIVAL_REMINDERS", "false")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (releaseStore != null) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    packaging {
        resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")

    implementation(composeBom)
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")
    implementation("androidx.biometric:biometric:1.1.0")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    implementation("com.google.android.gms:play-services-location:21.3.0")
    implementation("org.maplibre.gl:android-sdk:11.13.5")
    implementation("io.coil-kt:coil-compose:2.7.0")
    implementation("androidx.glance:glance-appwidget:1.1.1")
    implementation("androidx.glance:glance-material3:1.1.1")
    implementation("androidx.work:work-runtime-ktx:2.10.0")

    testImplementation("junit:junit:4.13.2")
    debugImplementation("androidx.compose.ui:ui-tooling")
}
