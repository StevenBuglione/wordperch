# The Rust server's Nix image this one adds the web reader to; see the last stage.
ARG WORDPERCH_SERVER_IMAGE=wordperch-server:local

# Compile the portable web bundle on the builder, even for a different target CPU.
FROM --platform=$BUILDPLATFORM docker.io/library/eclipse-temurin:17-jdk-jammy@sha256:8fa8154a51eb54bcc7d2579576ed1003beeb81e1efd6b9b2e2bee92d3e42ece3 AS reader
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl git unzip xz-utils zip libglu1-mesa python3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10002 builder
USER builder
WORKDIR /home/builder
ENV PATH="/home/builder/flutter/bin:${PATH}" FLUTTER_SUPPRESS_ANALYTICS=true CI=true
# Pin both the release and its commit before executing the SDK.
RUN git clone --depth 1 --branch 3.47.4 https://github.com/flutter/flutter.git flutter \
    && test "$(git -C flutter rev-parse HEAD)" = 9584c6713b324636289d067944a46fd6b49df14b \
    && flutter precache --web
COPY --chown=builder:builder apps/flutter/pubspec.yaml apps/flutter/pubspec.lock apps/flutter/
RUN cd apps/flutter && flutter pub get --enforce-lockfile
COPY --chown=builder:builder apps/flutter/ apps/flutter/
COPY --chown=builder:builder tools/dev/flutter-reader tools/dev/
COPY --chown=builder:builder gradle/wordperch-version.txt gradle/
COPY design/brand/web/ design/brand/web/
RUN tools/dev/flutter-reader

# The server is the Nix image (#270, M10 decision D10): the Rust server and its content helper as the service user
# 10001, its owner-only state, assets and secrets folders, pdfium, the agent runtime's helpers, the CA bundle, the time
# zones and a busybox shell, with the WORDPERCH_* defaults this file used to set. Load and name it first:
#   docker tag "$(docker load -q -i "$(nix build --no-link --print-out-paths .#wordperch-image)" \
#     | sed -n 's/^Loaded image: //p')" wordperch-server:local
# This stage adds only the web reader.
FROM ${WORDPERCH_SERVER_IMAGE}
COPY --from=reader /home/builder/apps/flutter/build/reader /opt/wordperch/web
