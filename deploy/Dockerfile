FROM docker.io/library/node:24.21.0-bookworm-slim@sha256:d6aa754f16b3197301076f047b5def2f02ea1dbbc2ca920407d46d7ec7f87b20 AS web
WORKDIR /build
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY vite.config.ts server.html ./
COPY apps/web/ apps/web/
COPY src/astryx-themes.ts src/indexed-store.ts src/reader.ts src/words.ts src/focus.ts src/
COPY src/themes/ src/themes/
RUN npm run build:server-web

FROM docker.io/library/eclipse-temurin:17-jdk-jammy@sha256:8fa8154a51eb54bcc7d2579576ed1003beeb81e1efd6b9b2e2bee92d3e42ece3 AS jvm
WORKDIR /build
COPY gradlew build.gradle.kts settings.gradle.kts settings-gradle.lockfile gradle.properties ./
COPY gradle/ gradle/
COPY shared/core/ shared/core/
COPY services/server/ services/server/
RUN ./gradlew --no-daemon --console=plain :services:server:installDist

FROM docker.io/library/eclipse-temurin:17-jre-jammy@sha256:fd8fcfc0a08450cb9989b780d5c2d4e62d10d94bb7a0624e41d5431dc09fbaf9
RUN groupadd --system --gid 10001 wordperch && useradd --system --uid 10001 --gid wordperch wordperch \
    && install -d -o wordperch -g wordperch -m 0700 /var/lib/wordperch/state /var/lib/wordperch/assets /var/lib/wordperch/secrets
COPY --from=jvm /build/services/server/build/install/wordperch /opt/wordperch
COPY --from=web /build/dist-server /opt/wordperch/web
ENV PATH="/opt/wordperch/bin:${PATH}" \
    WORDPERCH_STATE_DIR="/var/lib/wordperch/state" \
    WORDPERCH_ASSETS_DIR="/var/lib/wordperch/assets" \
    WORDPERCH_WEB_DIR="/opt/wordperch/web" \
    WORDPERCH_BIND_ADDRESS="0.0.0.0" \
    WORDPERCH_PORT="8785"
USER 10001:10001
CMD ["wordperch"]
