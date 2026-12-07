default:
    @just --list

fmt:
    cargo fmt --all

lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p bowshock --all-targets -- -D warnings
    cargo clippy -p bowshock --all-targets --features cfd -- -D warnings
    cargo clippy -p bowshock-app-core --all-targets --features cfd -- -D warnings
    cargo clippy -p bowshock-chrome --all-targets --features cfd -- -D warnings
    cargo clippy -p bowshock-simulate --all-targets --features cfd -- -D warnings
    cargo clippy -p bowshock-analyze --all-targets --features cfd -- -D warnings
    cargo clippy -p bowshock-build --all-targets --features cfd -- -D warnings
    cargo clippy -p bowshock --all-targets --features parts -- -D warnings
    cargo clippy -p bowshock-parts --all-targets --features server -- -D warnings

test:
    cargo test -p bowshock-model -p bowshock-motors -p bowshock-sim -p bowshock-ui -p bowshock-app-core -p bowshock-chrome -p bowshock-simulate -p bowshock-analyze -p bowshock-build -p bowshock -p bowshock-parts -p bowshock-parts-ui
    cargo test -p bowshock-app-core -p bowshock-analyze -p bowshock-build -p bowshock-chrome -p bowshock-simulate -p bowshock --features cfd
    cargo test -p bowshock-parts --features server
    cargo test -p bowshock --features parts

test-cfd:
    cargo test --release -p bowshock-cfd -p bowshock-reference -p bowshock-cases -p bowshock-core

ui-smoke:
    ICED_TEST_BACKEND=tiny-skia cargo run -q -p bowshock -- drive --example crates/bowshock/scripts/shell.drive target/drive-smoke/shell
    ICED_TEST_BACKEND=tiny-skia cargo run -q -p bowshock -- drive --example crates/bowshock/scripts/simulate.drive target/drive-smoke/simulate
    ICED_TEST_BACKEND=tiny-skia cargo run -q -p bowshock -- drive --example crates/bowshock/scripts/unsaved-modal.drive target/drive-smoke/unsaved
    ICED_TEST_BACKEND=tiny-skia BOWSHOCK_PARTS_CATALOG=crates/bowshock-parts/tests/fixtures/mini_catalog.bin cargo run -q -p bowshock --features parts -- drive --example crates/bowshock/scripts/parts.drive target/drive-smoke/parts

ui-all:
    #!/usr/bin/env bash
    set -u
    cargo build -q -p bowshock
    failed=()
    for script in crates/bowshock/scripts/*.drive; do
        name=$(basename "$script" .drive)
        case "$name" in cfd*|flow*|*-3d*|optimize|remote-compute|share-compute|gallery|plot|plot-standalone|parts) continue ;; esac
        flag=""
        head -4 "$script" | grep -q -- '--example' && flag="--example"
        env_vars=$(sed -n 's/^# env: *//p' "$script" | head -1)
        env $env_vars ICED_TEST_BACKEND=tiny-skia perl -e 'alarm shift; exec @ARGV' 300 target/debug/bowshock drive $flag "$script" "target/drive-all/$name" || failed+=("$name")
    done
    if [ ${#failed[@]} -gt 0 ]; then echo "failed: ${failed[*]}"; exit 1; fi

ci: lint test test-cfd ui-smoke

run:
    cargo run --release -p bowshock -- --example
