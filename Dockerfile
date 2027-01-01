FROM rust:1-bookworm AS builder
WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install --no-install-recommends -y ca-certificates git \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /build/target/release/website /usr/local/bin/website
COPY docs ./docs
COPY static ./static

# Include the upstream repository so the file browser and commit links work.
# The repository is cloned again on each image build.
RUN git clone --depth 1 --branch main https://github.com/net-4/samlike.git ./samlike

ENV HOST=0.0.0.0
ENV REPO_DIR=/app/samlike

# Blog posts live in their own repository. BLOG_GITHUB_TOKEN and ADMIN_PASSWORD
# are secrets, so they are set on the server and not here.
ENV BLOG_REPO=https://github.com/net-4/samlike-blog.git
ENV BLOG_AUTHOR="shrehanrajsingh <67099026+shrehanrajsingh@users.noreply.github.com>"

CMD ["website"]
