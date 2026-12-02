# API 서버 이미지 (Cloud Run에서 실행). 웹은 Vercel이 따로 빌드한다.
# 빌드: docker build -t posy-api .
# 실행: docker run -p 8080:8080 -e DATABASE_URL=... -e WORKER_TOKEN=... posy-api

# 1단계: 빌드. rust-toolchain.toml과 같은 Rust 버전, 실행 단계와 같은 Debian(bookworm)
FROM rust:1.100.0-slim-bookworm AS build
WORKDIR /src
# 워크스페이스는 모든 멤버 크레이트가 있어야 빌드된다. 마이그레이션은 컴파일 때 바이너리에 들어간다
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# --locked: Cargo.lock과 다른 버전을 받지 않는다(로컬·CI와 같은 의존성)
# 캐시 마운트: 다시 빌드할 때 받은 크레이트와 컴파일 결과를 재사용한다(이미지에는 들어가지 않는다)
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p api \
    && cp target/release/api /api

# 2단계: 실행. distroless는 셸·패키지 관리자 없이 실행에 필요한 C 라이브러리만 있어 작고 공격면이 적다.
# nonroot: root가 아닌 사용자로 실행한다. TLS 인증서 목록은 바이너리에 들어 있다(webpki)
FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=build /api /app/api
# 꽃 재료(약 36MB). 서버가 켜질 때 한 번 읽는다
COPY assets/manifest.json /app/assets/manifest.json
COPY assets/flowers /app/assets/flowers
ENV ASSETS_DIR=/app/assets \
    API_ADDR=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["/app/api"]
