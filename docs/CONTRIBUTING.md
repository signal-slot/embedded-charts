# Contributing to embedded-charts

Thank you for your interest in contributing to embedded-charts! This document provides guidelines and information for contributors.

## 🚀 Getting Started

### Prerequisites

- Rust 1.88.0 or later (the MSRV, `rust-version` in `Cargo.toml`)
- Git
- SDL2 development files (e.g. `libsdl2-dev`), needed by `cargo test` and the desktop examples
- Basic understanding of embedded systems and graphics programming

### Development Setup

1. **Clone the repository:**
   ```bash
   git clone https://github.com/signal-slot/embedded-charts.git
   cd embedded-charts
   ```

2. **Install dependencies:**
   ```bash
   cargo build
   ```

3. **Install the cross targets and the MSRV toolchain:**
   ```bash
   rustup target add thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf
   rustup toolchain install 1.88.0   # MSRV check
   ```
   `thumbv6m-none-eabi` is the no_std gate, `thumbv8m.main-none-eabi` is the
   Cortex-M33 board and the stack-usage harness, and `riscv32imac-unknown-none-elf`
   covers the RISC-V platform module.

   *Optional:* building for Xtensa (`xtensa-esp32-none-elf`, ESP32) needs the esp
   toolchain, installed with [espup](https://github.com/esp-rs/espup)
   (`cargo install espup && espup install`). It is not required for normal development.

4. **Run tests:**
   ```bash
   cargo test
   ```

5. **Review commands** (run these before sending a change):
   ```bash
   cargo fmt --check
   cargo clippy --all-targets --all-features -- -D warnings
   cargo test
   cargo test --all-features
   cargo +1.88.0 check --all-features
   cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts
   ```

6. **Run examples:**
   ```bash
   cargo run --example line_chart
   cargo run --example bar_chart
   ```

## 📋 Development Guidelines

### Code Quality Standards

- **Formatting:** Use `cargo fmt` before committing
- **Linting:** Ensure `cargo clippy --all-targets --all-features -- -D warnings` passes
- **Testing:** Add tests for new functionality
- **Documentation:** Document all public APIs with examples

### Code Style

- Follow Rust naming conventions
- Use meaningful variable and function names
- Keep functions focused and small
- Prefer explicit error handling over panics
- Use `#[must_use]` for important return values

### Feature Development

- All new features should be behind feature flags when appropriate
- Maintain `no_std` compatibility
- Consider memory usage and performance implications
- Add comprehensive tests and documentation

### Feature combinations

- Every chart, rendering and memory feature must build alone with `--no-default-features`.
- Every chart feature must build and pass its tests with each math backend alone
  (`floating-point`, `libm-math`, `fixed-point`, `integer-math`, `cordic-math`).
  Backends can be enabled together; the highest wins, by the precedence
  `floating-point` > `libm-math` > `fixed-point` > `cordic-math` > `integer-math`
  (see `Cargo.toml`).
- Tests that need floating point are gated on the `floating-point` feature.
- No feature except `alloc`, `std` and `capture` adds a use of alloc.

Run the sweep before sending a change that touches features or `cfg` gates:

```bash
scripts/feature_sweep.sh                # everything
scripts/feature_sweep.sh --host --quick # host builds only, reduced set
scripts/feature_sweep.sh --thumb        # thumbv6m-none-eabi and thumbv8m.main-none-eabi
```

- `--host` runs the host builds only; `--thumb` runs the two thumb targets only
  (`rustup target add thumbv6m-none-eabi thumbv8m.main-none-eabi` first).
- `--no-test` skips `cargo test` and only checks; `--quick` runs a reduced set.
- It keeps going after a failure; `-k` is accepted and changes nothing.
- It prints a summary table of the failing combinations and exits nonzero on any
  failure. Logs are written under `target/feature-sweep/`.
- The `features.yml` workflow runs it with `--quick` on pushes and pull requests to
  `main` and `develop`.

## 🔧 Project Structure

```
embedded-charts/
├── src/
│   ├── chart/          # Chart implementations
│   ├── data/           # Data structures and series
│   ├── style/          # Styling and themes
│   ├── axes/           # Axis system
│   ├── grid/           # Grid system
│   ├── legend/         # Legend system
│   ├── render/         # Rendering primitives
│   ├── animation.rs    # Animation system
│   ├── dashboard/      # Dashboard layouts
│   ├── platform/       # Platform-specific modules
│   ├── math/           # Math abstraction layer
│   └── prelude.rs      # Convenient re-exports
├── examples/           # Example applications
├── tests/              # Integration tests
└── docs/               # Documentation
```

## 🎯 Areas for Contribution

### High Priority
- Bug fixes and performance improvements
- Documentation improvements
- Additional chart types
- Better error messages
- Platform-specific optimizations

### Medium Priority
- New styling options
- Additional animation effects
- More comprehensive examples
- Accessibility features

### Low Priority
- Code cleanup and refactoring
- Additional utility functions
- Performance benchmarks

## 📝 Pull Request Process

1. **Fork the repository** and create a feature branch
2. **Make your changes** following the coding guidelines
3. **Add tests** for new functionality
4. **Update documentation** as needed
5. **Run the review commands** listed under Development Setup, plus the docs build:
   ```bash
   cargo doc --no-deps
   ```
6. **Submit a pull request** with a clear description

### Pull Request Guidelines

- **Title:** Use a clear, descriptive title
- **Description:** Explain what changes you made and why
- **Testing:** Describe how you tested your changes
- **Breaking Changes:** Clearly mark any breaking changes
- **Documentation:** Update relevant documentation

## 🐛 Bug Reports

When reporting bugs, please include:

- **Environment:** Rust version, target platform, feature flags
- **Steps to reproduce:** Clear, minimal reproduction steps
- **Expected behavior:** What you expected to happen
- **Actual behavior:** What actually happened
- **Code sample:** Minimal code that demonstrates the issue

## 💡 Feature Requests

For feature requests, please provide:

- **Use case:** Why is this feature needed?
- **Proposed solution:** How should it work?
- **Alternatives:** What alternatives have you considered?
- **Implementation:** Any thoughts on implementation approach?

## 🧪 Testing

### Running Tests

```bash
# Run all tests
cargo test

# Run tests for specific features
cargo test --no-default-features --features "std,line"

# Check the crate builds without default features
cargo build --no-default-features

# Run one integration test file (tests/integration_tests.rs)
cargo test --test integration_tests
```

### Writing Tests

- Add unit tests for new functions and methods
- Add integration tests for new chart types
- Test edge cases and error conditions
- Ensure tests work in `no_std` environments

## 📚 Documentation

### API Documentation

- Document all public APIs with rustdoc
- Include code examples in documentation
- Explain parameters and return values
- Document error conditions

### Examples

- Create focused examples for new features
- Ensure examples compile and run correctly
- Include comments explaining key concepts
- CI builds the examples but does not run them, so run new ones yourself

## 🔄 Release Process

Releases follow semantic versioning:

- **Patch (0.x.y):** Bug fixes, documentation updates
- **Minor (0.x.0):** New features, non-breaking changes; before 1.0, also breaking changes
- **Major (x.0.0):** Breaking changes, from 1.0 on

Pushing a `v*` tag starts [release.yml](../.github/workflows/release.yml),
which publishes to crates.io. A published version cannot be replaced or
removed, only yanked. Before pushing the tag:

1. **Choose the version** by [POLICY.md](POLICY.md). A patch release must not
   contain breaking changes, raise the minimum Rust version or raise the minimum
   version of a public dependency.

2. **Set the version** in `Cargo.toml`, then update every `Cargo.lock` that
   records it (the nested crates are built with `--locked`):
   ```bash
   for lock in $(git grep -l '^name = "embedded-charts"$' -- '*Cargo.lock'); do
     cargo update -p embedded-charts --manifest-path "$(dirname "$lock")/Cargo.toml"
   done
   ```
   Then check that no lock file, nested ones included, still has the old
   version:
   ```bash
   scripts/version_lock_check.sh
   ```

3. **Date the changelog.** In [CHANGELOG.md](CHANGELOG.md), rename
   `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` and add a new, empty
   `## [Unreleased]` above it. The release notes are the section whose heading
   starts with `## [X.Y.Z]`. Update the comparison links at the end of the file.

4. **Update the other places that name the version.** Find them with:
   ```bash
   git grep -nE '\b0\.4(\.0)?"|v0\.4\.0|for 0\.4\.0|0\.4\.0\)|next release' -- README.md src examples docs/MIGRATION.md ':!*.lock'
   ```
   Replace `0.4` in the pattern with the last release. At 0.4.0 these are:
   - `README.md`: the dependency snippets, and the paragraph and docs.rs link
     about what the released version lacks
   - `src/lib.rs`: the dependency snippets in the crate documentation
   - `examples/boards/rp2040-st7789/README.md` and
     `examples/boards/stm32f4-ssd1306/README.md`
   - `examples/memory_report.rs`: the printed title
   - `docs/MIGRATION.md`: the title ("to the next release")

5. **Commit and check.** Run the review commands listed under Development Setup,
   then look through the files that will be published and compare the API with
   the last release (`cargo install cargo-semver-checks --locked`):
   ```bash
   cargo package --list
   cargo semver-checks check-release --baseline-version 0.4.0 --release-type minor
   cargo semver-checks check-release --baseline-version 0.4.0 --release-type minor --all-features
   ```
   Keep `--release-type minor`: without it, a new `0.x.0` version skips every
   check. A failure is a breaking change: list it under "Breaking changes" in
   the changelog, and do not release it as a patch.

   Last, with everything committed, build the package from the commit you are
   going to tag. This fails on uncommitted changes, an out-of-date `Cargo.lock`
   or a package that does not build:
   ```bash
   cargo package --locked
   ```

6. **Wait for green CI** on the release commit on `main`, and check by hand that
   it passed on exactly that commit, not on an earlier or later one:
   `https://github.com/signal-slot/embedded-charts/commits/<commit>` shows its
   checks. `main` has no branch protection, so a commit on it may have failed or
   unfinished checks, or none at all, and release.yml does not look at them.

7. **Read the release notes** as the workflow will write them:
   ```bash
   bash scripts/release_notes.sh X.Y.Z docs/CHANGELOG.md \
     https://github.com/signal-slot/embedded-charts/blob/vX.Y.Z/docs/CHANGELOG.md | less
   ```
   Check that the highlights and the breaking changes are there, and that there
   is no warning about a missing section. A section over 124,000 bytes is
   shortened: the breaking changes move to the front, the text is cut at the end
   of a line and a link to the full changelog follows.

8. **Check whether the repository has immutable releases switched on**
   (Settings, "Releases", "Enable release immutability"). If it has, the tag and
   the assets of a release cannot be changed once it is public, and its tag name
   cannot be used again. "Re-run all jobs" then fails at the asset uploads after
   the release is public.

9. **Check the crates.io token.** release.yml does not test it before
   `cargo publish`, and publishing 0.4.0 probably failed because of it.
   - In the crates.io account settings, under "API Tokens": it has not expired,
     it has the `publish-update` scope, and its crate scope, if it has one,
     includes `embedded-charts`.
   - In the GitHub repository settings, under "Secrets and variables",
     "Actions": when `CARGO_REGISTRY_TOKEN` was last set. It must be no older
     than the token you just checked.

   If in doubt, create a new token and replace the secret.

10. **Look at the [GitHub Actions queue](https://github.com/signal-slot/embedded-charts/actions).**
    A tag may wait a long time behind other runs before its jobs start.

11. **Tag that commit and push the tag:**
    ```bash
    git tag vX.Y.Z <commit>
    git push origin vX.Y.Z
    ```

### Pre-releases

For a version such as `0.5.0-rc.1`, the changelog needs its own heading,
`## [0.5.0-rc.1]`; the `## [0.5.0]` section is not used for it. The GitHub
release is marked as a pre-release. A requirement of `"0.5.0-rc.1"` also accepts
later versions, so users who want exactly this one must write `"=0.5.0-rc.1"`.

### What the workflow does

The jobs run in this order:

1. The quality checks, side by side: `version-check` (the tag matches
   `Cargo.toml`, the changelog has a section for the version, and the release
   notes script passes its test), `formatting-check`, `clippy-check`,
   `test-check`, `msrv-check` (Rust 1.88.0), `backend-test-check` (the other
   maths backends), `no-std-check`,
   `feature-combinations-check`, `security-check` and `verify-docs-rs`.
   `all-checks-passed` waits for all of them.
2. `create-release` writes the release notes with `scripts/release_notes.sh` and
   creates a **draft** GitHub release, which the public cannot see. A missing
   changelog section does not get this far: it stops the release in
   `version-check`.
3. `build-artifacts` builds the archives on three platforms and attaches them to
   the draft.
4. `publish-crates` runs `cargo publish`. This cannot be undone.
5. `publish-release` makes the draft public. At the same time,
   `post-release-check` checks that crates.io serves the new version and that a
   new project can use it.
6. `release-complete` prints a summary.

### If a job fails

First check whether the version is
[on crates.io](https://crates.io/crates/embedded-charts/versions).

If a job failed before the crate was published, only a draft exists, or nothing:

- For an outside cause (network, token, runner), fix it and choose "Re-run
  failed jobs".
- If the code must change, delete the draft and the tag
  (`git push origin :refs/tags/vX.Y.Z` and `git tag -d vX.Y.Z`), fix, and tag
  again.

| Failed job | What to do |
|---|---|
| A quality check or `all-checks-passed` | Nothing was created. Follow the two points above. |
| `create-release`, `build-artifacts` | The crate is not published. Follow the two points above. |
| `publish-crates`, version not on crates.io | Follow the two points above. |
| `publish-crates`, version on crates.io from the tagged commit | Re-run the failed jobs. This is safe: publishing is skipped. |
| `publish-crates`, version on crates.io from another commit | Delete the draft, whose archives come from the wrong commit, and release a new version. |
| `publish-release` | Re-run the failed jobs, or publish the draft by hand. |
| `post-release-check` | The crate is published. The crates.io index can lag behind: wait a few minutes and re-run the failed jobs. If a new project cannot use the crate, yank it and release a new version. |
| `release-complete` | It only prints text. Re-run it. |

- A published version can only be yanked
  (`cargo yank embedded-charts --version X.Y.Z`), never replaced.
- A re-run uses the old commit, also for the workflow file. A fix to
  `release.yml` therefore needs a new tag. If the crate is already published,
  that means a new version.
- If the draft was deleted by hand, choose "Re-run all jobs". Re-running only the
  failed jobs can end with `publish-release` creating a public release without
  notes or assets.
- "Re-run all jobs" writes the release notes again from the changelog, so notes
  edited by hand on GitHub are lost.
- GitHub allows re-runs for 30 days.

## 📄 License

By contributing to embedded-charts, you agree that your contributions will be licensed under the same terms as the project (MIT OR Apache-2.0).

## 🤝 Code of Conduct

We are committed to providing a welcoming and inclusive environment for all contributors. Please be respectful and professional in all interactions.

## 📞 Getting Help

- **Issues:** Open an issue for bugs, feature requests or questions
- **Email:** Contact the maintainers directly for sensitive issues

## 🙏 Recognition

All contributors will be recognized in the project's acknowledgments. Significant contributions may be highlighted in release notes.

Thank you for contributing to embedded-charts!