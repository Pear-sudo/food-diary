FROM node:26-alpine AS frontend
WORKDIR /app
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend ./
RUN npm run build

FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY migrations migrations
COPY --from=frontend /app/dist frontend/dist
RUN cargo build --release --locked && mkdir /data

# The binary is static and carries the frontend, SQLite and time zone data with it.
FROM scratch
COPY --from=build /app/target/release/food-diary /food-diary
COPY --from=build --chown=1000:1000 /data /data
USER 1000:1000
ENV FOOD_DIARY_DB=/data/food-diary.db FOOD_DIARY_LISTEN=0.0.0.0:8080
VOLUME /data
EXPOSE 8080
ENTRYPOINT ["/food-diary"]
CMD ["serve"]
