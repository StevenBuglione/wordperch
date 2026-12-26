# Sourced by the native builder and the local Apple archive command.
# Each build works on its own copy of the reader with the same dependencies, assets,
# account sources, release labels and entry point. Never stage signing keys.
if ! command -v flutter >/dev/null; then
  export PATH="$HOME/.cache/wordperch/sdk-3.50.3/flutter/bin:$HOME/.cache/wordperch/flutter-review/sdk/bin:$PATH"
fi
stage_tool="$root/tools/dev/stage_reuse.py"

# Names what the build does from here on. steps_taken then says how long each named step took.
step() {
  local now=$SECONDS
  [[ -z ${doing:-} ]] || spent="${spent:+$spent, }$doing $((now - began)) s"
  doing="$1" began=$now
}
steps_taken() {
  step ""
  echo "Time: $spent. All of it: $SECONDS s"
}

# These make the folder $1 hold exactly the sources a reader is built from. Files are compared by content, so an
# unchanged file keeps its date and a compiler can reuse its work. A file that is gone here is removed there.
# What Flutter and CocoaPods generate is never copied from this checkout, and stays where it was generated.
generated=(--exclude=.gradle --exclude=.cxx --exclude=local.properties --exclude=Generated.xcconfig
           --exclude=flutter_export_environment.sh --exclude=ephemeral --exclude=Pods --exclude=xcuserdata
           --exclude=build --exclude=.symlinks --exclude='GeneratedPluginRegistrant.*'
           --exclude=/Runner.xcodeproj/project.xcworkspace/xcshareddata/swiftpm)
stage_reader() {
  mkdir -p "$1"
  rsync -rlp --checksum --delete --exclude=/studio --exclude=/studio.dart --exclude=/experiments \
    --exclude=/main.dart lib/ "$1/lib/"
  rsync -rlp --checksum --delete --exclude='/*.jpg' assets/ "$1/assets/"
  rsync -rlp --checksum --delete shaders/ "$1/shaders/"
  rsync -rlp --checksum pubspec.yaml pubspec.lock "$1/"
}
stage_host() {
  rsync -rlp --checksum --delete "${generated[@]}" --exclude='*.keystore' --exclude='*.jks' \
    --exclude=key.properties "$platform/" "$1/$platform/"
}
stage_swift() {
  rsync -rlp --checksum --delete "${generated[@]}" --include='*/' --include='*.swift' --exclude='*' ios/ "$1/ios/"
}

locked_packages() {
  if [[ ${WORDPERCH_OFFLINE_BUILD:-0} == 1 ]]; then
    flutter pub get --enforce-lockfile --offline
  else
    flutter pub get --enforce-lockfile --offline || flutter pub get --enforce-lockfile
  fi
}

# Takes the folder $1 for this build, waiting for another build that uses it. The lock belongs to this shell
# and everything it starts, so it ends with the build even after a crash. The folder is emptied unless the
# last build there used the same Xcode, Flutter SDK and build scripts. With a checkout $2, the folder keeps one
# build for each checkout that uses it.
claim_reused() {
  mkdir -p "$1"
  reuse="$(cd "$1" && pwd -P)"
  exec 9>"$reuse/lock"
  python3 "$stage_tool" hold 9 "$reuse"
  if [[ -n ${2:-} ]]; then
    python3 "$stage_tool" take "$reuse" "$2"
    reuse="$reuse/current"
  fi
  tools="$(python3 "$stage_tool" tools "$(command -v flutter)" "$root/tools/dev/flutter-stage.sh" "$stage_tool" "$0")"
  if [[ ! -f $reuse/tools || $(cat "$reuse/tools") != "$tools" ]]; then
    find "$reuse" -mindepth 1 -maxdepth 1 ! -name lock ! -name checkout -exec rm -rf -- {} +
  fi
  stage="$reuse/app"
}

# Xcode's compilation cache, kept in the folder $1. It finds a compiler's result by everything that went into
# it, so a build can only get back what the same sources, settings and Xcode would produce again.
compilation_cache() {
  mkdir -p "$1"
  cached=(COMPILATION_CACHE_ENABLE_CACHING=YES "COMPILATION_CACHE_CAS_PATH=$1" COMPILATION_CACHE_LIMIT_SIZE=4G)
}

args=(--no-pub --build-name="$version" --build-number="$build" --target=lib/native_main.dart
      --dart-define="WORDPERCH_VERSION=$version" --dart-define="WORDPERCH_BUILD=$build")
if [[ ${WORDPERCH_STORE_BUILD:-} == true ]]; then
  args+=(--dart-define=WORDPERCH_STORE_BUILD=true)
fi
