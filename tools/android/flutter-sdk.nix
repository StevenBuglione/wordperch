{ pkgs ? import <nixpkgs> {
    config = { allowUnfree = true; android_sdk.accept_license = true; };
  }
}:
let
  base = (pkgs.androidenv.composeAndroidPackages {
    platformVersions = [ "31" "35" "36" "37" ];
    buildToolsVersions = [ "36.0.0" ];
    toolsVersion = null;
    includeEmulator = false;
    includeSystemImages = false;
    includeCmake = true;
    cmakeVersions = [ "3.22.1" ];
    includeNDK = true;
    ndkVersions = [ "28.2.13676358" ];
  }).androidsdk;
in base
