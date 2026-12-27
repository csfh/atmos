# Recipes run on the processors that .cargo/cpus allows, if there is such a file. See .cargo/limit.
set shell := [".cargo/sh", "-cu"]

version := `sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml`
goflags := "-trimpath -ldflags='-s -w -X github.com/csfh/atmos/backend/internal/protocol.Version=" + version + "'"
# What releases are built in: an older glibc than any Omarchy has, and a linker for ARM.
builder := "atmos-builder"
native := "-C target-cpu=native"
# What `just tune` recorded, if it ever ran. Its name changes with it, as cargo looks at no more than that.
drawing := `ls -d "$PWD"/target/tune/*.profdata 2>/dev/null || true`
own := native + if drawing == "" { "" } else { " -C profile-use=" + drawing }
# Any processor of the last 15 years has what the second level of x86-64 asks for. ARM has it all from the start.
level := "-C target-cpu=x86-64-v2"
in_builder := 'docker run --rm ${ATMOS_CPUS:+--cpuset-cpus="$ATMOS_CPUS"} --user "$(id -u):$(id -g)" -v "$PWD:/atmos" -w /atmos -e CARGO_HOME=/atmos/target/release-cargo'

# Build the backend and the window.
build: backend
    cargo build

# Write what the window has to know of atmosd in Rust, then build bin/atmosd.
backend:
    cd backend && go run ./cmd/rustgen
    # Swapped in whole: a running atmosd notices the new one and becomes it.
    cd backend && CGO_ENABLED=0 go build {{goflags}} -o ../bin/atmosd.new ./cmd/atmosd
    mv -f bin/atmosd.new bin/atmosd

# Build what stands in for atmosd where the window is tested or timed: it says what atmosd would of a machine that the
# test describes.
standin:
    cd backend && CGO_ENABLED=0 go build -trimpath -o ../bin/standin ./cmd/standin

# Open the window.
run *args: backend
    cargo run -- {{args}}

# Install this build for the current user. `just install --as NAME` picks another command name. It is made for the
# processor of this machine, which draws a tenth faster than what goes for all of them.
install *args: backend
    RUSTFLAGS="{{own}}" cargo build --release
    target/release/atmos install {{args}}

# Record which code draws the pages, for `just install` to make fast. It takes a minute or two and needs Docker, for a
# tool of Rust's. Once is enough: pages are drawn a seventh faster from then on, also after changes.
tune: standin
    docker build -t {{builder}} packaging
    rm -rf target/tune/raw && mkdir -p target/tune/raw
    CARGO_TARGET_DIR=target/tune RUSTFLAGS="{{native}} -C profile-generate=$PWD/target/tune/raw" cargo bench --bench frames
    {{in_builder}} {{builder}} sh -c '"$(rustc --print target-libdir)"/../bin/llvm-profdata merge \
        -o target/tune/merged target/tune/raw'
    rm -rf target/tune/raw target/tune/*.profdata
    mv target/tune/merged target/tune/$(sha256sum target/tune/merged | cut -c1-12).profdata

# Everything that must pass. The Rust tests talk to bin/atmosd and to bin/standin, so those are built first.
test: backend standin _checks

[parallel]
_checks: _go _rust

_go: _lint_go
    cd backend && go test -race ./...

_rust: _lint_rust
    cargo test --workspace

# That nothing is unused, that no function is longer than 100 lines in Rust, or has more than 15 ways through it in Go,
# and what else the tools for both find.
# Check how both sides are written. `just test` does that first.
[parallel]
lint: _lint_go _lint_rust

_lint_go:
    cd backend && test -z "$(gofmt -l . | tee /dev/stderr)" && go vet ./...
    @# What has a shorter way to say it in this version of Go.
    cd backend && test -z "$(go fix -diff ./... | tee /dev/stderr)"
    cd backend && go tool -modfile=tools.mod staticcheck ./...
    cd backend && go tool -modfile=tools.mod unparam ./...
    @# It prints what nothing uses, and ends well all the same.
    cd backend && test -z "$(go tool -modfile=tools.mod deadcode -test ./... | tee /dev/stderr)"
    cd backend && go tool -modfile=tools.mod gocyclo -over 15 -ignore _test .

_lint_rust:
    cargo fmt -p atmos --check
    cargo clippy --workspace --all-targets -- -D warnings

# How long each page takes to draw. `just bench sound` measures only that one.
bench *page: standin
    RUSTFLAGS="{{own}}" cargo bench --bench frames -- {{page}}

# Build the archives of a release into dist/, for x86_64 and ARM. Needs Docker.
package:
    docker build -t {{builder}} packaging
    rm -rf dist && mkdir dist
    just _record
    just _package x86_64 amd64
    just _package aarch64 arm64
    cd dist && sha256sum *.tar.gz > SHA256SUMS

# Record which code draws the pages, for the compiler to make fast. A window drawn with it takes a seventh less.
_record: standin
    rm -rf target/release-record/raw && mkdir -p target/release-cargo target/release-record/raw
    {{in_builder}} -e CARGO_TARGET_DIR=/atmos/target/release-record \
        -e RUSTFLAGS="{{level}} -C profile-generate=/atmos/target/release-record/raw" \
        {{builder}} cargo bench --profile dist --locked --target x86_64-unknown-linux-gnu --bench frames
    {{in_builder}} {{builder}} sh -c '"$(rustc --print target-libdir)"/../bin/llvm-profdata merge \
        -o target/release-record/drawing.profdata target/release-record/raw'

_package arch goarch:
    mkdir -p dist/{{arch}}
    {{in_builder}} -e CARGO_TARGET_DIR=/atmos/target/release-build \
        -e RUSTFLAGS="{{ if arch == "x86_64" { level } else { "" } }} -C profile-use=/atmos/target/release-record/drawing.profdata" \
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
