default:
    @just --list

fmt:
    cargo fmt --all

lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p bowshock --all-targets -- -D warnings
    cargo clippy -p bowshock --all-targets --features cfd -- -D warnings

test:
    cargo test -p bowshock-model -p bowshock-motors -p bowshock-sim -p bowshock
    cargo test -p bowshock --features cfd

test-cfd:
    cargo test --release -p bowshock-cfd -p bowshock-reference -p bowshock-cases -p bowshock-core

ui-smoke:
    ICED_TEST_BACKEND=tiny-skia cargo run -q -p bowshock -- drive --example crates/bowshock/scripts/shell.drive target/drive-smoke/shell
    ICED_TEST_BACKEND=tiny-skia cargo run -q -p bowshock -- drive --example crates/bowshock/scripts/simulate.drive target/drive-smoke/simulate
    ICED_TEST_BACKEND=tiny-skia cargo run -q -p bowshock -- drive --example crates/bowshock/scripts/unsaved-modal.drive target/drive-smoke/unsaved

ui-all:
    #!/usr/bin/env bash
    set -u
    failed=()
    for script in crates/bowshock/scripts/*.drive; do
        name=$(basename "$script" .drive)
        case "$name" in cfd*|flow*|*-3d*|optimize|remote-compute|share-compute) continue ;; esac
        flag=""
        head -4 "$script" | grep -q -- '--example' && flag="--example"
        example=""
        grep -q 'BOWSHOCK_EXAMPLE=two_stage' "$script" && example=two_stage
        BOWSHOCK_EXAMPLE=$example ICED_TEST_BACKEND=tiny-skia cargo run -q -p bowshock -- drive $flag "$script" "target/drive-all/$name" || failed+=("$name")
    done
    if [ ${#failed[@]} -gt 0 ]; then echo "failed: ${failed[*]}"; exit 1; fi

ci: lint test test-cfd ui-smoke

run:
    cargo run --release -p bowshock -- --example
