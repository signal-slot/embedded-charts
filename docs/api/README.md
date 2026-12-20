# Public API listings

`public-api-default.txt` (default features) and `public-api-all-features.txt` (`--all-features`) list every public item of the crate, one per line, in the format of `cargo public-api -ss` (blanket and auto-trait impls omitted).

Tool: `public-api` 0.53.0 (the library behind `cargo-public-api` 0.53.0) reading nightly rustdoc JSON (format version 61). `cargo-public-api` itself is not installable on images without the OpenSSL headers, so a 15-line wrapper is used; its source is in section 7 of [../API_REVIEW.md](../API_REVIEW.md). On a machine where it builds, `cargo public-api -ss` and `cargo public-api -ss --all-features` give the same output.

Reproduce, from the repository root:

```sh
rustup toolchain install nightly --profile minimal
cargo build --release --manifest-path "$CONNECTED_DEPS_DIR/public-api-list/Cargo.toml"
PUBLIC_API_LIST="$CONNECTED_DEPS_DIR/public-api-list/target/release/public-api-list" docs/api/generate.sh
git diff --exit-code docs/api
```

A different nightly can change the rustdoc JSON format version; the wrapper fails then, and `public-api` must be bumped to the matching version.

CI enforces this: the `Public API` workflow (`.github/workflows/public-api.yml`) runs the same steps with a pinned nightly (`nightly-2026-12-13`) and `public-api` 0.53.0, and fails on any `git diff` in `docs/api`, so a public API change has to update these listings in the same change. When you bump the nightly or `public-api`, change both in the workflow together.
