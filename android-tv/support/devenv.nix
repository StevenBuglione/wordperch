{ pkgs, ... }:
let
  android = pkgs.androidenv.composeAndroidPackages {
    platformVersions = [ "36" ];
    buildToolsVersions = [ "35.0.0" ];
    includeEmulator = false;
    includeSystemImages = false;
    includeNDK = false;
    includeCmake = false;
    toolsVersion = null;
  };
in {
  packages = [ pkgs.jdk17 pkgs.gradle android.androidsdk ];
  env.JAVA_HOME = "${pkgs.jdk17}";
  env.ANDROID_HOME = "${android.androidsdk}/libexec/android-sdk";
}
