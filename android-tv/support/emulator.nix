# Build with nix-build android-tv/support/emulator.nix -o /tmp/wordperch-tv-sdk.
{ pkgs ? import <nixpkgs> {
    config = { allowUnfree = true; android_sdk.accept_license = true; };
  }
}:
(pkgs.androidenv.composeAndroidPackages {
  platformVersions = [ "36" ];
  buildToolsVersions = [ "35.0.0" ];
  toolsVersion = null;
  includeEmulator = true;
  includeSystemImages = true;
  systemImageTypes = [ "android-tv" ];
  abiVersions = [ "x86_64" ];
  includeCmake = false;
  includeNDK = false;
}).androidsdk
