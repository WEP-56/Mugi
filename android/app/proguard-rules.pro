# Gson reflection models
-keepattributes Signature, InnerClasses, EnclosingMethod, *Annotation*
-dontwarn com.google.gson.**
-keep class com.google.gson.** { *; }

# AndroidSVG renders bundled card artwork by name and style
-keep class com.caverock.androidsvg.** { *; }
-dontwarn com.caverock.androidsvg.**

# Keep Gson-serialized session and migration models
-keep class dev.mugi.browser.live.Session { *; }
-keep class dev.mugi.browser.live.Library { *; }
-keep class dev.mugi.browser.contract.** { *; }
-keep class dev.mugi.browser.migrate.ParsedItem { *; }
-keep class dev.mugi.browser.ui.CardDesign { *; }
-keep class dev.mugi.browser.update.AndroidRelease { *; }
-keep class dev.mugi.browser.update.RemoteAsset { *; }
-keep class dev.mugi.browser.update.SemVer { *; }

# Coroutines & WebKit optional runtime classes
-dontwarn kotlinx.coroutines.**
-dontwarn androidx.webkit.**
