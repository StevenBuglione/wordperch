# One Gradle build makes the server and the web app (the Compose screens compiled to WebAssembly, the same UI as the
# phone, tablet and TV apps). Gradle configures every included project, so the whole Gradle tree is copied.
FROM docker.io/library/eclipse-temurin:17-jdk-jammy@sha256:8fa8154a51eb54bcc7d2579576ed1003beeb81e1efd6b9b2e2bee92d3e42ece3 AS build
# The Kotlin/Wasm build runs its own Node.js, which needs libatomic.
RUN apt-get update && apt-get install -y --no-install-recommends libatomic1 && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY gradlew build.gradle.kts settings.gradle.kts settings-gradle.lockfile gradle.properties ./
COPY gradle/ gradle/
COPY build-logic/ build-logic/
COPY kotlin-js-store/ kotlin-js-store/
COPY shared/ shared/
COPY services/ services/
COPY plugins/ plugins/
COPY ui/ ui/
COPY apps/web-kmp/ apps/web-kmp/
COPY apps/personal/build.gradle.kts apps/personal/
COPY design/brand/web/ design/brand/web/
COPY apps/connector/ apps/connector/
COPY apps/android/ apps/android/
RUN ./gradlew --no-daemon --console=plain :services:server:installDist :apps:web-kmp:verifyWebDistribution

FROM docker.io/library/eclipse-temurin:17-jre-jammy@sha256:fd8fcfc0a08450cb9989b780d5c2d4e62d10d94bb7a0624e41d5431dc09fbaf9
RUN groupadd --system --gid 10001 wordperch && useradd --system --uid 10001 --gid wordperch wordperch \
    && install -d -o wordperch -g wordperch -m 0700 /var/lib/wordperch/state /var/lib/wordperch/assets /var/lib/wordperch/secrets
COPY --from=build /build/services/server/build/install/wordperch /opt/wordperch
COPY --from=build /build/apps/web-kmp/build/dist/wasmJs/productionExecutable /opt/wordperch/web
ENV PATH="/opt/wordperch/bin:${PATH}" \
    WORDPERCH_STATE_DIR="/var/lib/wordperch/state" \
    WORDPERCH_ASSETS_DIR="/var/lib/wordperch/assets" \
    WORDPERCH_WEB_DIR="/opt/wordperch/web" \
    WORDPERCH_BIND_ADDRESS="0.0.0.0" \
    WORDPERCH_PORT="8785"
USER 10001:10001
CMD ["wordperch"]
