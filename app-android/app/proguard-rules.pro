# TELEEE R8 rules (AGENT-UI). Keep JNA + UniFFI runtime/reflection surface;
# obfuscation stays enabled globally (BAB 7.6).
-keep class com.sun.jna.** { *; }
-keep class uniffi.** { *; }
-dontwarn com.sun.jna.**
-dontwarn uniffi.**
-keep class io.github.akunaiku2ux.teleee.** { *; }
