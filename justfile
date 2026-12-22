# Build the backend and the window.
build: backend
    cargo build

# Write the Rust side of the metric definitions, then build bin/atmosd.
backend:
    cd backend && go run ./cmd/metricgen
    # Swapped in whole: a running atmosd notices the new one and becomes it.
    cd backend && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o ../bin/atmosd.new ./cmd/atmosd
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
