// FAS-08, ARQ-05, ARQ-09, ARQ-10, DIS-02, DIS-04, FFI-06, SEC-05
plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.ktlint)
}

val versionCanonica: String = rootProject.file("../VERSION").readText(Charsets.UTF_8).trim()
val partesVersion = versionCanonica.split(".").map { it.toIntOrNull() ?: 0 }
val codigoVersion: Int =
    (partesVersion.getOrElse(0) { 0 } * 10_000) +
        (partesVersion.getOrElse(1) { 0 } * 100) +
        partesVersion.getOrElse(2) { 0 }

val rutaKeystore: String? =
    System.getenv("VXPM_KEYSTORE_PATH") ?: providers.gradleProperty("vxpm.keystore.path").orNull
val passKeystore: String? =
    System.getenv("VXPM_KEYSTORE_PASSWORD") ?: providers.gradleProperty("vxpm.keystore.password").orNull
val aliasKey: String? =
    System.getenv("VXPM_KEY_ALIAS") ?: providers.gradleProperty("vxpm.key.alias").orNull
val passKey: String? =
    System.getenv("VXPM_KEY_PASSWORD") ?: providers.gradleProperty("vxpm.key.password").orNull
val tieneKeystoreRelease =
    !rutaKeystore.isNullOrBlank() &&
        !passKeystore.isNullOrBlank() &&
        !aliasKey.isNullOrBlank() &&
        !passKey.isNullOrBlank() &&
        file(rutaKeystore).exists()

android {
    namespace = "cu.vxpm.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "cu.vxpm.android"
        minSdk = 26
        targetSdk = 35
        versionCode = maxOf(1, codigoVersion)
        versionName = versionCanonica

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        vectorDrawables {
            useSupportLibrary = true
        }
        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        }
    }

    signingConfigs {
        if (tieneKeystoreRelease) {
            create("release") {
                storeFile = file(rutaKeystore!!)
                storePassword = passKeystore
                keyAlias = aliasKey
                keyPassword = passKey
                enableV1Signing = true
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            versionNameSuffix = "-debug"
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            if (tieneKeystoreRelease) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    sourceSets {
        getByName("main") {
            // ARQ-09 / ARQ-10: consumir directamente tema y cadenas generadas (fuente única de verdad).
            java.srcDir("../../generated/android/theme")
            // G2 / DP-08: set único de iconos (ImageVector generados).
            java.srcDir("../../generated/android/iconos")
            // ARQ-09 / G1: acceso tipado a los textos oficiales.
            java.srcDir("../../generated/android/textos")
            res.srcDir("../../generated/android/res")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
        jniLibs {
            useLegacyPackaging = false
        }
    }

    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            isReturnDefaultValues = true
            all { test ->
                listOf(
                    "robolectric.offline",
                    "robolectric.dependency.dir",
                    "robolectric.dependency.repo.url",
                    "robolectric.dependency.repo.id",
                ).forEach { prop ->
                    System.getProperty(prop)?.let { test.systemProperty(prop, it) }
                }
            }
        }
    }

    lint {
        abortOnError = false
        checkReleaseBuilds = false
    }
}

ktlint {
    version.set(libs.versions.ktlintEngine.get())
    android.set(true)
    ignoreFailures.set(false)
    filter {
        exclude { elem ->
            val path = elem.file.path.replace('\\', '/')
            path.contains("/cu/vxpm/core/") ||
                path.contains("/generated/android/") ||
                path.contains("/build/")
        }
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.google.material)

    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)

    implementation(libs.kotlinx.coroutines.android)
    implementation("net.java.dev.jna:jna:${libs.versions.jna.get()}@aar")

    debugImplementation(libs.androidx.compose.ui.tooling)
    debugImplementation(libs.androidx.compose.ui.test.manifest)

    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.robolectric)
    testImplementation(libs.androidx.test.core)
    testImplementation(libs.accessibility.test.framework)
    testImplementation(platform(libs.androidx.compose.bom))
    testImplementation(libs.androidx.compose.ui.test.junit4)
    testImplementation(libs.jna.jvm)
}
