# Build with a directory containing the native release binary as context.
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && install -d -m 0700 -o 1000 -g 1000 /data
LABEL org.opencontainers.image.source="https://github.com/everruns/agentd" \
      org.opencontainers.image.licenses="MIT"
COPY --chmod=755 agentd /usr/local/bin/agentd
USER 1000:1000
WORKDIR /data
EXPOSE 7700
ENTRYPOINT ["agentd"]
CMD ["serve", "--data", "/data", "--listen", "0.0.0.0:7700"]
