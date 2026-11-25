# Runtime image for the TimeStack sync server. Build the binary first
# (build/ci.sh builds target/release/timestack-server), copy it next to this
# file, then: docker build -t timestack-sync .
FROM debian:bookworm-slim
RUN useradd --system --no-create-home timestack
COPY timestack-server /usr/local/bin/timestack-server
USER timestack
EXPOSE 8080
CMD ["timestack-server"]
