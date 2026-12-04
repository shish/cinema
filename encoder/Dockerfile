FROM astral/uv:0.13.12-alpine AS base
WORKDIR /app
# the default is /root/.uv, which isn't usable when running as a non-root user
ENV HOME=/home/nonroot
COPY --from=mwader/static-ffmpeg:9.0.2 /ffmpeg /ffprobe /usr/local/bin/
RUN --mount=type=bind,source=pyproject.toml,target=pyproject.toml \
    --mount=type=bind,source=uv.lock,target=uv.lock \
    uv sync --locked --no-dev
COPY . /app

FROM base AS test
RUN uv sync --locked && \
    uv run pytest && \
    uv run ruff check && \
    uv run ty check

FROM base AS production
RUN uv sync --locked --no-dev
VOLUME /source
VOLUME /processed
ENTRYPOINT ["/app/.venv/bin/encoder", "--source", "/media/source", "--processed", "/media/processed"]
CMD ["all", "--loop", "600"]
