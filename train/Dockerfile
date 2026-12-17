# Repeats the learned driver's training and measurements. Not deployed.
# Build from the repository root:
#   docker build -f train/Dockerfile -t cart-robot-train .
#   docker run --rm -v "$PWD/runs:/src/runs" cart-robot-train
FROM rust:1.100.1-slim@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578
COPY --from=ghcr.io/astral-sh/uv:0.13.13@sha256:b22461f453ec935bce4a4c3f81f6a0b108868936a28d19ba268187a561bb27af /uv /bin/uv
RUN useradd --uid 10001 --create-home --shell /usr/sbin/nologin train
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates crates
COPY catalog catalog
COPY walks walks
COPY train train
RUN chown -R train /src
USER 10001
ENV UV_LINK_MODE=copy UV_PYTHON_INSTALL_DIR=/home/train/python
WORKDIR /src/train
# The simulator is built from source into the Python environment.
RUN uv sync --locked --no-dev
CMD ["uv", "run", "--no-sync", "python", "-m", "cartdrive.dagger"]
