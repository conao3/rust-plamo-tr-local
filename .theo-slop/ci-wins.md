# CI execution time

## One measured opportunity

Cache Cargo's registry index, compressed crates and git tree for the
development shell in .github/workflows/ci.yml:17. A local restore and
fetch saved **65.364 seconds** of dependency preparation in one trial.
This is a VM estimate. GitHub transfer time, queue wait, compilation
and the two Nix builds are outside the measurement.

| Operation | Wall seconds |
| --- | ---: |
| Empty Cargo home, cargo fetch --locked | 73.440 |
| Same home, cargo fetch --locked | 0.592 |
| Create 511,974,506-byte archive on miss | 3.993 |
| Extract into empty home | 4.262 |
| cargo fetch --locked after extraction | 3.814 |

The hit estimate is 73.440 - 4.262 - 3.814. The full warm tree includes
unpacked registry sources and overstates the benefit. A remote hit must
transfer the archive in under 65.364 seconds before other overhead.
Validate on runners before enabling. Use an OS, architecture and Cargo.lock
key, with writes limited to trusted builds. Include git/checkouts for the
llama.cpp submodule. Keep credentials and target/ out of this cache.

Reproduction on the four-CPU Cloud VM with Rust 1.101.0 during a native build
uses Bash real time for each operation.

```bash
export CARGO_HOME=$(mktemp -d)
time cargo fetch --locked
time cargo fetch --locked
archive=$(mktemp)
time tar --zstd -cf "$archive" -C "$CARGO_HOME" git registry/cache registry/index
export CARGO_HOME=$(mktemp -d)
time tar --zstd -xf "$archive" -C "$CARGO_HOME"
time cargo fetch --locked
```

## Other checks

The single check job has no explicit Nix store persistence, PR concurrency
group or timeout. Cancellation scoped to the same PR could avoid stale work.
A timeout caps hangs. Neither has measured savings here. Nix is unavailable
in this VM. Cargo caching applies to make check, while buildRustPackage
uses its own locked sources. The default and Vulkan outputs exercise
different backends. Keep both. No forced single-job setting or cargo install
step appears. Clippy and tests share the checkout.

The two uses entries match actions.lock release tags actions/checkout@v7.0.1
and cachix/install-nix-action@v32.1.1. No workflow edit is included.

WORKFLOW_ACTIONS_LOCK_NEEDED: no
