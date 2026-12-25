version := `sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml`
goflags := "-trimpath -ldflags='-s -w -X github.com/csfh/atmos/backend/internal/protocol.Version=" + version + "'"
# What releases are built in: an older glibc than any Omarchy has, and a linker for ARM.
builder := "atmos-builder"

# Build the backend and the window.
build: backend
    cargo build

# Write the Rust side of the metric definitions, then build bin/atmosd.
backend:
    cd backend && go run ./cmd/metricgen
    # Swapped in whole: a running atmosd notices the new one and becomes it.
    cd backend && CGO_ENABLED=0 go build {{goflags}} -o ../bin/atmosd.new ./cmd/atmosd
    mv -f bin/atmosd.new bin/atmosd

# Open the window.
run *args: backend
    cargo run -- {{args}}

# Install this build for the current user. `just install --as NAME` picks another command name.
install *args: backend
    cargo build --release
    target/release/atmos install {{args}}

# Everything that must pass. The Rust tests talk to bin/atmosd, so it is built first.
test: backend _checks

[parallel]
_checks: _go _rust

_go:
    cd backend && go vet ./... && go test -race ./...

_rust:
    cargo clippy --all-targets -- -D warnings
    cargo test

# How long each page takes to draw. `just bench sound` measures only that one.
bench *page:
    cargo bench --bench frames -- {{page}}

# Build the archives of a release into dist/, for x86_64 and ARM. Needs Docker.
package:
    docker build -t {{builder}} packaging
    rm -rf dist && mkdir dist
    just _package x86_64 amd64
    just _package aarch64 arm64
    cd dist && sha256sum *.tar.gz > SHA256SUMS

_package arch goarch:
    mkdir -p target/release-cargo dist/{{arch}}
    docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/atmos" -w /atmos \
        -e CARGO_HOME=/atmos/target/release-cargo -e CARGO_TARGET_DIR=/atmos/target/release-build \
        {{builder}} cargo build --profile dist --locked --target {{arch}}-unknown-linux-gnu
    cp target/release-build/{{arch}}-unknown-linux-gnu/dist/atmos LICENSE README.md dist/{{arch}}/
    cd backend && CGO_ENABLED=0 GOOS=linux GOARCH={{goarch}} go build {{goflags}} -o ../dist/{{arch}}/atmosd ./cmd/atmosd
    tar -C dist/{{arch}} --owner=0 --group=0 -czf dist/atmos-{{version}}-linux-{{arch}}.tar.gz atmos atmosd LICENSE README.md
    rm -r dist/{{arch}}

# Outside main it is a pre-release, which nobody is updated to. To give it to everybody, the original Atmos
# included: gh release edit v1.2.3 --prerelease=false --latest
# Publish the version in Cargo.toml on GitHub, with everything tested and built first.
release: _releasable test package
    gh release create "v{{version}}" dist/*.tar.gz dist/SHA256SUMS --title "Atmos {{version}}" --generate-notes \
        --target "$(git rev-parse HEAD)" $([ "$(git branch --show-current)" = main ] || echo --prerelease)

_releasable:
    #!/bin/sh
    set -eu
    fail() { echo "$*" >&2; exit 1; }
    [ -z "$(git status --porcelain)" ] || fail "Commit everything first."
    git fetch -q origin
    [ "$(git rev-parse HEAD)" = "$(git rev-parse '@{u}')" ] || fail "Push this branch first."
    ! gh release view "v{{version}}" >/dev/null 2>&1 || fail "v{{version}} is out already. Raise the version in Cargo.toml."
