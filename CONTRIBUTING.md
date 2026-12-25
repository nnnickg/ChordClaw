# Contributing

Keep PRs small. Tell me what changed, why and how you tested it. If you
skipped a check, say which one and why.

Leave build output, local caches, personal config and credentials out of
the PR. Report vulnerabilities [privately](SECURITY.md).

## Before opening a PR

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo test -p chordclaw-wasm --no-default-features --features identify --locked
cargo test -p chordclaw-wasm --all-features --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

## Coverage, benchmarks and dependency checks

```sh
cargo llvm-cov -p chordclaw-core --lib --locked --summary-only --fail-under-lines 90
cargo bench -p chordclaw-core --bench perf --locked
cargo deny check
```

The WASM benchmark runs the compiled bindings in Node.js and checks query replay.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version "$(scripts/chordclaw-version.sh wasm-bindgen)"
scripts/bench-wasm.sh
```
