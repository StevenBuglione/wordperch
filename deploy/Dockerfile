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

FROM docker.io/library/eclipse-temurin:17-jdk-jammy@sha256:8fa8154a51eb54bcc7d2579576ed1003beeb81e1efd6b9b2e2bee92d3e42ece3 AS build
WORKDIR /build
COPY gradlew build.gradle.kts settings.gradle.kts settings-gradle.lockfile gradle.properties ./
COPY gradle/ gradle/
COPY build-logic/ build-logic/
COPY shared/ shared/
COPY services/ services/
COPY plugins/ plugins/
COPY apps/connector/ apps/connector/
COPY tools/dev/opencode/ tools/dev/opencode/
RUN --mount=type=cache,target=/root/.gradle \
    ./gradlew --no-daemon --console=plain -Pwordperch.serverOnly=true :services:server:installDist

FROM docker.io/library/eclipse-temurin:17-jre-jammy@sha256:fd8fcfc0a08450cb9989b780d5c2d4e62d10d94bb7a0624e41d5431dc09fbaf9
RUN groupadd --system --gid 10001 wordperch && useradd --system --uid 10001 --gid wordperch wordperch \
    && install -d -o wordperch -g wordperch -m 0700 /var/lib/wordperch/state /var/lib/wordperch/assets /var/lib/wordperch/secrets
COPY --from=build /build/services/server/build/install/wordperch /opt/wordperch
COPY --from=reader /home/builder/apps/flutter/build/reader /opt/wordperch/web
ENV PATH="/opt/wordperch/bin:${PATH}" \
    WORDPERCH_STATE_DIR="/var/lib/wordperch/state" \
    WORDPERCH_ASSETS_DIR="/var/lib/wordperch/assets" \
    WORDPERCH_WEB_DIR="/opt/wordperch/web" \
    WORDPERCH_BIND_ADDRESS="0.0.0.0" \
    WORDPERCH_PORT="8785"
USER 10001:10001
CMD ["wordperch"]
