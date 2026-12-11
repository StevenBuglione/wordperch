# Android SDK for building every WordPerch Android target and running the phone, tablet and TV emulators.
# Build: nix-build tools/android/sdk.nix -o .android-sdk   (then ANDROID_HOME=$PWD/.android-sdk/libexec/android-sdk)
{ pkgs ? import <nixpkgs> {
    config = { allowUnfree = true; android_sdk.accept_license = true; };
  }
}:
let
  base = (pkgs.androidenv.composeAndroidPackages {
    platformVersions = [ "37" "36" ];
    buildToolsVersions = [ "36.0.0" ];
    toolsVersion = null;
    includeEmulator = true;
    includeSystemImages = true;
    systemImageTypes = [ "android-tv" "default" ];
    abiVersions = [ "x86_64" ];
    includeCmake = false;
    includeNDK = false;
  }).androidsdk;
  # Compose 1.13 compiles against API 37.1, a minor SDK release nixpkgs does not list yet.
  # Taken from Google's SDK repository and checked against the checksum it publishes.
  platform371 = pkgs.runCommand "android-platform-37.1" {
    src = pkgs.fetchurl {
      url = "https://dl.google.com/android/repository/platform-37.1_r01.zip";
      sha1 = "62aeba1ec09c2b1fdf888e79549daf678fa0d75f";
    };
    nativeBuildInputs = [ pkgs.unzip ];
  } ''
    mkdir -p $out/libexec/android-sdk/platforms
    cd $out/libexec/android-sdk/platforms
    unzip -q $src
    [ -d android-37.1 ] || mv */ android-37.1
    # The local package record sdkmanager would write, from the repository entry for this platform.
    sed -e 's|platforms;android-37.0|platforms;android-37.1|' \
        -e 's|<api-level>37.0</api-level>|<api-level>37.1</api-level>|' \
        -e 's|<extension-level>22</extension-level>|<extension-level>23</extension-level>|' \
        -e 's|<revision><major>2</major></revision>|<revision><major>1</major></revision>|' \
        -e 's|Android SDK Platform 37.0|Android SDK Platform 37.1|' \
        ${base}/libexec/android-sdk/platforms/android-37.0/package.xml > android-37.1/package.xml
  '';
  # The Liquid Glass library (io.github.kyant0:backdrop 2.0.2) compiles against API 37.2. Same source and check.
  platform372 = pkgs.runCommand "android-platform-37.2" {
    src = pkgs.fetchurl {
      url = "https://dl.google.com/android/repository/platform-37.2_r02.zip";
      sha1 = "d52b3062af96f7c4dfdca5a479cd1db33ae83762";
    };
    nativeBuildInputs = [ pkgs.unzip ];
  } ''
    mkdir -p $out/libexec/android-sdk/platforms
    cd $out/libexec/android-sdk/platforms
    unzip -q $src
    [ -d android-37.2 ] || mv */ android-37.2
    sed -e 's|platforms;android-37.0|platforms;android-37.2|' \
        -e 's|<api-level>37.0</api-level>|<api-level>37.2</api-level>|' \
        -e 's|<extension-level>22</extension-level>|<extension-level>24</extension-level>|' \
        -e 's|Android SDK Platform 37.0|Android SDK Platform 37.2|' \
        ${base}/libexec/android-sdk/platforms/android-37.0/package.xml > android-37.2/package.xml
  '';
in
pkgs.symlinkJoin { name = "androidsdk"; paths = [ base platform371 platform372 ]; }
