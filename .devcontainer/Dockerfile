FROM python:3.14-slim

# Minimal tools for Python + Rust development.
# Native Linux GUI deps (GTK/XCB/xkbcommon/clang) are intentionally omitted:
# - macOS desktop is built/run natively on macOS (not in this container)
# - WASM/web builds do not need them
# Add the Linux GUI packages back only if you need to build/run the native Linux desktop binary inside this container.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
       curl \
       git \
       ca-certificates \
       build-essential \
       pkg-config \
       bubblewrap \
    && rm -rf /var/lib/apt/lists/*

# Install Google Antigravity CLI (agy) — binary goes into ~/.local/bin
RUN curl -fsSL https://antigravity.google/cli/install.sh | bash
ENV PATH="${HOME}/.local/bin:${PATH}"

# Install uv (Python)
ENV UV_INSTALL_DIR="/root/.local"
RUN curl -LsSf https://astral.sh/uv/install.sh | sh
ENV PATH="${UV_INSTALL_DIR}/bin:${PATH}"

# Install Rust (stable) + wasm target for the web build
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:${PATH}
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal \
    && rustup target add wasm32-unknown-unknown \
    && rustup component add rustfmt \
    && chmod -R a+w ${RUSTUP_HOME} ${CARGO_HOME}

# Default git identity for commits made in this devcontainer (override as needed)
RUN git config --system user.name "Saravanakumar Periyaswamy" \
    && git config --system user.email "saravan@outlook.com" \
    && git config --global user.name "Saravanakumar Periyaswamy" \
    && git config --global user.email "saravan@outlook.com"

RUN curl -fsSL https://opencode.ai/install | bash

# Install OpenAI Codex CLI
RUN CODEX_NON_INTERACTIVE=1 curl -fsSL https://chatgpt.com/codex/install.sh | sh

# Install Claude Code CLI
RUN curl -fsSL https://claude.ai/install.sh | bash

# Agent CLI defaults. These settings are baked into the container user's home.
RUN mkdir -p /root/.codex /root/.gemini/antigravity-cli /root/.claude /root/.config/opencode
COPY .devcontainer/config/codex-config.toml /root/.codex/config.toml
COPY .devcontainer/config/agy-settings.json /root/.gemini/antigravity-cli/settings.json
COPY .devcontainer/config/claude-settings.json /root/.claude/settings.json
COPY .devcontainer/config/opencode.json /root/.config/opencode/opencode.json
