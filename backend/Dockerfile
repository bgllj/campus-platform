FROM rust:1.101.0-bookworm AS build
WORKDIR /src
COPY backend/Cargo.* ./
COPY backend/tests tests
COPY backend/src src
COPY backend/migrations migrations
RUN --mount=type=cache,target=/usr/local/cargo/registry cargo build --release --locked -j 4 && strip target/release/campus-api

FROM debian:bookworm-slim
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=build /src/target/release/campus-api /usr/local/bin/
USER 10001:10001
ENTRYPOINT ["campus-api"]
CMD ["serve"]
