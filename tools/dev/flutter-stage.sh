# Sourced by the native builder and the local Apple archive command.
# Each invocation owns an isolated copy with the same dependencies, assets,
# account sources, release labels and entry point. Never stage signing keys.
if ! command -v flutter >/dev/null; then
  export PATH="$HOME/.cache/wordperch/sdk-3.50.3/flutter/bin:$HOME/.cache/wordperch/flutter-review/sdk/bin:$PATH"
fi
stage="$(mktemp -d "$PWD/build/host.XXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
cp -R lib pubspec.yaml pubspec.lock assets shaders "$stage/"
rm -f "$stage"/assets/*.jpg
rm -rf "$stage"/lib/{studio,studio.dart,experiments,main.dart}
rsync -a --exclude=.gradle --exclude=.cxx --exclude=local.properties \
  --exclude=Generated.xcconfig --exclude=flutter_export_environment.sh --exclude=ephemeral \
  --exclude=Pods --exclude=xcuserdata --exclude=build --exclude=.symlinks --exclude='*.keystore' \
  --exclude='*.jks' --exclude=key.properties "$platform" "$stage/"
cd "$stage"
if [[ ${WORDPERCH_OFFLINE_BUILD:-0} == 1 ]]; then
  flutter pub get --enforce-lockfile --offline
else
  flutter pub get --enforce-lockfile --offline || flutter pub get --enforce-lockfile
fi
args=(--no-pub --build-name="$version" --build-number="$build" --target=lib/native_main.dart
      --dart-define="WORDPERCH_VERSION=$version" --dart-define="WORDPERCH_BUILD=$build")
if [[ ${WORDPERCH_STORE_BUILD:-} == true ]]; then
  args+=(--dart-define=WORDPERCH_STORE_BUILD=true)
fi
