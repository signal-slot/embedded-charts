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
- The gate (`scripts/ci/gate.sh`) runs it with `--quick` on pull requests and
  pushes to `main`.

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
4. **Update documentation** as needed, and write the
   [changelog entry](#changelog-entries) in the commit message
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

### Changelog entries

A change does not edit [CHANGELOG.md](CHANGELOG.md), and normally it adds no
file to `docs/changelog.d/`. If users can notice the change, write its entry at
the end of the commit message body: a line `Changelog:`, or
`Changelog (breaking):` for a breaking change, followed by Markdown bullets.
Trailers such as `Co-Authored-By:` may follow after a blank line.

```text
fix: draw a pie slice of 0 degrees as nothing

Changelog:
- **Pie charts draw a slice of 0 degrees as nothing.** Before, it was a full circle.
```

A message can have both blocks. To correct or remove an older entry, say so in a
bullet. Pull requests are squashed or rebased when they are merged. When
squashing, keep the blocks in the message of the squashed commit. The changelog
is written from these entries when a release is made
([release step 3](#-release-process)).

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
removed, only yanked.

Start from an up-to-date `main` with no uncommitted changes, on a new branch
(for a patch release from an older commit, read
[that section](#a-patch-release-from-an-older-commit) first):

```bash
git switch main
git pull --ff-only
git switch -c release-X.Y.Z
```

You need the tools and targets of [Development Setup](#development-setup), push
access to the repository (`origin` below is `signal-slot/embedded-charts`, not a
fork) and about 20 GB of free disk space for the builds. In the commands,
replace `X.Y.Z` with the new version and `A.B.C` with the last released one.

Before pushing the tag:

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

3. **Gather the changelog entries, then date the changelog.** The entries of
   the changes since the last release are in their commit messages
   ([Changelog entries](#changelog-entries)). Neither
   `scripts/release_preflight.sh` nor release.yml notices if you skip them.
   The release workflow does not write them.
   ```bash
   git fetch --tags
   mkdir -p target
   scripts/changelog_entries.sh --no-ids vA.B.C..HEAD > target/entries.md 2> target/entries.log
   git rev-parse HEAD
   cat target/entries.log
   ```
   Note the hash that is printed: it is the last gathered commit (step 7). Read
   the log. Check every warning, and check that the change of each commit marked
   `(breaking commit)` is under "Breaking changes". The lines of the commits that
   changed `docs/CHANGELOG.md` themselves are in the file already.

   Copy the bullets of `target/entries.md` into `[Unreleased]` in
   [CHANGELOG.md](CHANGELOG.md), each under the subsection with the same name.
   Leave out what the file already holds, and bullets about internal tools or
   tests only. Where a bullet asks to correct or remove an older entry, do that.
   Make `### Breaking changes` the first subsection: release notes that are not
   shortened keep the order of the file.

   To correct the entries as fragments, you may instead follow
   [changelog.d](changelog.d/README.md) before you rename the heading. Use only
   one of the two ways, or entries appear twice. If changelog.d holds other
   fragments, run `scripts/changelog_fragments.sh assemble` before you rename the
   heading.

   Then rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` and add a new, empty
   `## [Unreleased]` above it. Move the note about commit messages back under
   the new heading. The release notes are the section whose heading starts with
   `## [X.Y.Z]`, so it must be complete in the commit you tag. You may write
   highlights directly under that
   heading, above the first `###` subsection; shortened release notes keep them
   on top. At the end of the file, change the `[Unreleased]` link to compare
   `vX.Y.Z...HEAD` and add this line below it:
   ```markdown
   [X.Y.Z]: https://github.com/signal-slot/embedded-charts/compare/vA.B.C...vX.Y.Z
   ```

4. **Update the other places that name the version.** Find them by setting `L`
   to the major and minor number of the last release, with the dot escaped:
   ```bash
   L='0\.4'
   git grep -nE "\b$L(\.[0-9]+)?\"|v$L\.[0-9]+|(for |embedded-charts/)$L\.[0-9]+|next release|\[Unreleased\]" -- README.md src examples docs/MIGRATION.md ':!*.lock'
   ```
   At 0.4.0 these are:
   - `README.md`: the dependency snippets, and the text about what the released
     version lacks, from "This README describes the unreleased version" to the
     docs.rs link, with the list between them. Delete all of it: the README now
     describes the released version.
   - `src/lib.rs`: the dependency snippets in the crate documentation
   - `examples/boards/rp2040-st7789/README.md` and
     `examples/boards/stm32f4-ssd1306/README.md`
   - `docs/MIGRATION.md`: the title (replace "the next release" with `X.Y.Z`)
     and `[Unreleased]` in the first paragraph (replace it with `[X.Y.Z]`)

   Also read [ROADMAP.md](../ROADMAP.md), which the command does not search:
   correct what it calls unreleased, and its milestones if they give this
   version number to other work.

   Write `X.Y.Z` where a full version stands and `X.Y` where only two numbers
   stand. For a [pre-release](#pre-releases), write the full version everywhere.

5. **Commit and check.** Commit all the changes:
   ```bash
   git commit -am "chore: release X.Y.Z"
   ```
   Run the checks of release.yml that neither CI nor the other commands here
   run. This needs `jq`, updates your stable and nightly Rust to the newest, and
   takes about 5 minutes longer the first time:
   ```bash
   scripts/release_preflight.sh X.Y.Z
   ```
   Then run the review commands listed under Development Setup. release.yml
   checks more than they do (see [What the workflow does](#what-the-workflow-does)).
   Last, check the files that will be published, and that the package builds and
   works for a user:
   ```bash
   scripts/package_check.sh
   ```
   Compare the API with the last release:
   ```bash
   cargo install cargo-semver-checks --locked
   cargo semver-checks check-release --baseline-version A.B.C --release-type minor
   cargo semver-checks check-release --baseline-version A.B.C --release-type minor --all-features
   ```
   Keep `--release-type minor`: without it, a new `0.x.0` version skips every
   check. If there are breaking changes, both commands fail and end with
   "semver requires new major version". This is expected in a minor release
   before 1.0. Check that every reported item is listed under "Breaking changes"
   in the changelog, add what is missing, and do not release it as a patch (go
   back to step 1). The reports can list hundreds of items, so compare by group:
   each removed module or prelude item, and each newly `#[non_exhaustive]` type,
   needs a bullet that names it or its group. Commit any fix and repeat this
   step.

6. **Read the release notes** as the workflow will write them:
   ```bash
   bash scripts/release_notes.sh X.Y.Z docs/CHANGELOG.md \
     https://github.com/signal-slot/embedded-charts/blob/vX.Y.Z/docs/CHANGELOG.md \
     target/release-notes.md
   less target/release-notes.md
   ```
   The script succeeds even if it finds no section, so read what it prints:
   there must be no warning about a missing section. The section must also have
   text: for a heading alone this script prints no warning, but
   `scripts/release_preflight.sh` (step 5) and release.yml both stop. Check that
   your highlights, if any, and the breaking changes are there. The script turns
   relative links into links to the files at the tag, but leaves a link to an
   anchor alone (`#...`) or to a place outside the repository as it is: write
   such a link as a full URL. A section over 124,000 bytes is shortened: the
   highlights stay on top, the breaking changes come next, the text is cut at the
   end of a line and a link to the full changelog follows. The script then prints
   a warning, and the entries at the end are missing from the notes. Shorten the
   changelog section if you want them there. Commit any correction.

7. **Get the release commit onto `main`.** Push the branch, open a pull
   request and merge it:
   ```bash
   git push -u origin release-X.Y.Z
   ```
   Then fetch the result. The commit printed last is the one to release; a
   merge may have given it another hash than yours:
   ```bash
   git switch main
   git pull --ff-only
   git rev-parse HEAD
   ```
   `main` may have got commits after step 3. Gather their entries, with the hash
   noted there:
   ```bash
   git fetch origin
   scripts/changelog_entries.sh --no-ids <last gathered commit>..origin/main
   ```
   Read the warnings and the commits it lists, as in step 3. If an entry or a
   line is missing from the section of the version, add it there on a new branch
   and repeat steps 5 to 7. The newest commit that you gathered is then the last
   gathered one.

   With nothing uncommitted, build the package from the commit to release. This
   fails on uncommitted changes, an out-of-date `Cargo.lock` or a package that
   does not build:
   ```bash
   cargo package --locked
   ```

8. **Check the release commit completely.** A later push to `main` may replace
   the CI run that still waits for this commit, and release.yml does not look at
   the checks. `main` has no branch protection either. So start every workflow in
   `.github/workflows` except `release.yml` by hand, once each, on a branch that stays at the release commit. A manual start
   takes a branch or a tag, not a hash. This needs
   [`gh`](https://cli.github.com), logged in:
   ```bash
   git push origin <commit>:refs/heads/check-X.Y.Z
   gh workflow run gate.yml --ref check-X.Y.Z
   gh workflow run nightly.yml --ref check-X.Y.Z -f weekly=true
   gh workflow run frdm-emulator.yml --ref check-X.Y.Z
   gh workflow run msrv-images.yml --ref check-X.Y.Z
   ```
   List the runs, with the full hash of the commit:
   ```bash
   gh run list --commit <commit> --event workflow_dispatch --limit 50
   ```
   There must be four runs, and all must succeed. Skipped or queued checks have
   not passed, and neither have cancelled ones: wait, or start the run again.
   Also look at all the checks of the commit, those of pushes too, on
   `https://github.com/signal-slot/embedded-charts/commits/<commit>`: none may
   have failed.
   `weekly=true` adds the weekly checks, which the nightly run otherwise leaves
   out except on a Monday (UTC): among them the feature combinations of the
   maths backends, the no-std checks in QEMU and the benchmarks. This run takes
   many hours. Its job stops after 360 minutes; if that cancels it, run all of
   its checks on your machine instead, on the release commit
   (`bash scripts/ci/nightly.sh --weekly`, on Linux; it installs what is missing,
   packages with `sudo`). `frdm-emulator.yml` runs the FRDM firmware in QEMU and
   `msrv-images.yml` checks that the board and emulator images are not empty with
   Rust 1.88.0; the gate and nightly scripts do neither. Then delete the branch:
   ```bash
   git push origin :refs/heads/check-X.Y.Z
   ```

   CI can take a day. release.yml uses the newest Rust and the newest security
   advisories, so a check can fail although nothing changed here. Right before
   the tag, on the release commit, run again:
   ```bash
   scripts/release_preflight.sh X.Y.Z
   cargo +stable clippy --all-targets --all-features -- -D warnings
   ```
   CI does not update the stable Rust of its machine, so yours may be newer than
   the one CI used: repeat all the review commands with it too.

9. **Check whether the repository has immutable releases switched on**
   (Settings, "Releases", "Enable release immutability"). If it has, the tag and
   the assets of a release cannot be changed once it is public, and its tag name
   cannot be used again. "Re-run all jobs" then fails at the asset uploads after
   the release is public.

10. **Check the crates.io token.** release.yml does not test it before
    `cargo publish`, and publishing 0.4.0 probably failed because of it.
    - In the crates.io account settings, under "API Tokens": it has not expired,
      it has the `publish-update` scope, and its crate scope, if it has one,
      includes `embedded-charts`.
    - In the GitHub repository settings: when the secret `CARGO_REGISTRY_TOKEN`
      was last set. Look at the environment `release` ("Environments") first. If
      it has no such secret, the repository secret is used ("Secrets and
      variables", "Actions"). It must be no older than the token you just
      checked.

    If in doubt, create a new token and replace the secret.

11. **Look at the [GitHub Actions queue](https://github.com/signal-slot/embedded-charts/actions).**
    A tag may wait a long time behind other runs before its jobs start.

12. **Tag that commit and push the tag.** First check that its workflow names
    the environment; this must print a line:
    ```bash
    git show <commit>:.github/workflows/release.yml | grep 'environment: release'
    ```
    The workflow line protects nothing if the environment has no reviewer. This
    must print a line `required_reviewers`:
    ```bash
    gh api repos/signal-slot/embedded-charts/environments/release --jq '.protection_rules[].type'
    ```
    If it does not, do the
    [one-time setup](#one-time-setup-the-release-environment) first. Then:
    ```bash
    git tag vX.Y.Z <commit>
    git push origin vX.Y.Z
    ```

After pushing the tag:

13. **Approve the publish job.** If the environment `release` has a required
    reviewer ([one-time setup](#one-time-setup-the-release-environment)),
    `publish-crates` waits for you. This comes after the checks, the draft
    release and its archives. Before you approve, look at the draft on the
    Releases page (notes and three archives) and check that the run is for the
    commit you meant to tag. Then, on the run's page, choose "Review
    deployments", select `release` and "Approve and deploy". "Reject" fails the
    run, and nothing is published. A job not approved within 30 days fails.

    If no approval is asked for, the environment has no reviewer or the tagged
    workflow does not name it. The publish job then runs at once.

### A patch release from an older commit

A patch release can be made from the last release instead of `main`. The tag
runs the `release.yml` of the tagged commit, not the one on `main`. Branch from
the release you patch and add the fixes:

```bash
git switch -c release-X.Y.Z vA.B.C
```

Follow the steps above, with these differences:

- **Add the environment line** to the `publish-crates` job if it is missing.
  The workflow of `v0.4.0` has none:
  ```yaml
    publish-crates:
      name: Publish to crates.io
      environment: release
  ```
  Without it, no approval is asked for. Once the repository secret is deleted,
  the job also has no token, and publishing fails.
- The scripts of the steps may be missing on an old commit. Step 2: run the
  check from `main`:
  ```bash
  git show origin/main:scripts/version_lock_check.sh > ../version_lock_check.sh
  bash ../version_lock_check.sh --root .
  ```
  Step 3: run the script that gathers the entries from `main` too:
  ```bash
  git show origin/main:scripts/changelog_entries.sh > ../changelog_entries.sh
  bash ../changelog_entries.sh --no-ids vA.B.C..HEAD
  ```
- Step 5: use `--release-type patch`. It must report no breaking change.
  Without `scripts/package_check.sh`, look through `cargo package --list` and run
  `cargo package --locked`.
- Step 6: without `scripts/release_notes.sh`, read the changelog section.
- Step 7: do not merge into `main`. Push the branch; its last commit is the one
  to release. Gather no late commits from `main`.
- Step 8: `gate.yml` does not run when this branch is pushed, and an older commit
  may have other workflows, or some without a manual start (those of `v0.4.0`
  have none). Start each workflow of the release commit that has
  `workflow_dispatch`, and expect one run for each. Where a workflow is missing
  or cannot be started, the review commands you ran yourself are the check.
- [What the workflow does](#what-the-workflow-does) and
  [the failure table](#if-a-job-fails) describe the workflow on `main`. An older
  one differs, so read it first. That of `v0.4.0` makes the GitHub release public
  before it publishes the crate.
- After the release, add its changelog section to `CHANGELOG.md` on `main`.

### Pre-releases

For a version such as `0.5.0-rc.1`, the changelog needs its own heading,
`## [0.5.0-rc.1]`; the `## [0.5.0]` section is not used for it. The GitHub
release is marked as a pre-release. A requirement such as `"0.5"` does not
select a pre-release. A requirement of `"0.5.0-rc.1"` also accepts later
versions, so users who want exactly this one must write `"=0.5.0-rc.1"`.

### One-time setup: the `release` environment

The `publish-crates` job names the environment `release`. The name alone
protects nothing. GitHub creates a missing environment without rules, and any
workflow on any pushed branch can read a repository secret. Do these steps once,
in this order:

1. In Settings, "Environments", create the environment `release`. Select
   "Required reviewers" and add yourself. With a single maintainer, leave
   "Prevent self-review" off. Under "Deployment branches and tags", choose
   "Selected branches and tags" and add a rule for **tags** matching `v*`. A
   branch rule would block every release.
2. Store a crates.io token with the `publish-update` scope in the environment:
   ```bash
   gh secret set CARGO_REGISTRY_TOKEN --env release --repo signal-slot/embedded-charts
   ```
3. Make sure the commit you will tag has a `release.yml` with
   `environment: release` (the check in step 12). A patch branch needs the line
   too. A tag without the line can be re-run for 30 days and still needs the
   repository secret.
4. Only then delete the repository secret:
   ```bash
   gh secret delete CARGO_REGISTRY_TOKEN --repo signal-slot/embedded-charts
   ```
5. In Settings, "Rules", "Rulesets", add a tag ruleset for `v*` that restricts
   creating, updating and deleting tags, and let repository admins bypass it.

### What the workflow does

The jobs run in this order:

1. The quality checks, side by side:
   - `version-check`: the tag matches `Cargo.toml`, the lock files name the
     version (`scripts/version_lock_check.sh`), the changelog has a section with
     text for it, the release notes script passes its test,
     `cargo package --locked` builds the package and `scripts/package_check.sh`
     passes
   - `formatting-check`, `clippy-check`, `test-check`
   - `msrv-check` (Rust 1.88.0), `backend-test-check` (the other maths backends)
   - `no-std-check`, `feature-combinations-check`
   - `security-check` (`cargo audit`), `verify-docs-rs`

   `all-checks-passed` waits for all of them.
2. `create-release` writes the release notes with `scripts/release_notes.sh` and
   creates a **draft** GitHub release, which the public cannot see. A missing
   changelog section does not get this far: it stops the release in
   `version-check`.
3. `build-artifacts` builds the archives on three platforms, without write
   access. `upload-artifacts` then attaches them to the draft.
4. `publish-crates` waits for the approval (step 13) and runs `cargo publish`.
   It does not build the package again. This cannot be undone.
5. `publish-release` makes the draft public. At the same time,
   `post-release-check` checks that crates.io reports the new version and that a
   new project can use it.
6. `release-complete` prints a summary.

### If a job fails

First check whether the version is
[on crates.io](https://crates.io/crates/embedded-charts/versions).

If a job failed before the crate was published, only a draft exists, or nothing:

- For an outside cause (network, token, runner), fix it and choose "Re-run
  failed jobs".
- If the code must change, delete the draft, if there is one, on the
  repository's Releases page, and delete the tag
  (`git push origin :refs/tags/vX.Y.Z` and `git tag -d vX.Y.Z`). Get the fix
  onto `main`, repeat steps 5 to 8 and tag the new commit.

| Failed job | What to do |
|---|---|
| `version-check` | Nothing was created. Read the end of the log of the failed step. Unless the network or the runner failed, re-running does not help: correct the version, lock files, changelog or package and tag again, as in the second point above. |
| Another quality check or `all-checks-passed` | Nothing was created. Follow the two points above. |
| `create-release`, `build-artifacts`, `upload-artifacts` | The crate is not published. Follow the two points above. If one or all of the archives have expired, choose "Re-run all jobs". |
| `publish-crates`, rejected | Nothing was published. "Re-run failed jobs" to decide again. |
| `publish-crates`, not approved in 30 days | Nothing was published, and it is too late to re-run. Delete the draft and the tag, and tag again. |
| `publish-crates`, "Cannot tell whether" or "its download failed" | crates.io did not answer as expected. This attempt uploaded nothing. Wait a few minutes and re-run the failed jobs. |
| `publish-crates`, version not on crates.io | Follow the two points above. |
| `publish-crates`, version on crates.io from the tagged commit, same files | Re-run the failed jobs. This is safe: publishing is skipped. If cargo then reports that the version already exists, crates.io did not report it yet: wait and re-run again. |
| `publish-crates`, "names this commit but has other files" | [Compare the files](#cratesio-has-this-version-with-other-files). |
| `publish-crates`, version on crates.io from another commit, or "the commit it was built from cannot be read" | Delete the draft, whose archives come from the wrong commit, and release a new version. If nobody you know published it, also revoke the token and yank the version. |
| `publish-release` | Re-run the failed jobs, or publish the draft by hand. |
| `post-release-check` | The crate is published. The crates.io index can lag behind: wait a few minutes and re-run the failed jobs. If a new project cannot use the crate, yank it and release a new version. |
| `release-complete` | It only prints text. Re-run it. |

- A published version can only be yanked
  (`cargo yank embedded-charts --version X.Y.Z`), never replaced. Keep its tag.
  Yanking needs your own crates.io token with the `yank` scope (`cargo login`);
  the token of step 10 need not have it.
- A re-run uses the old commit, also for the workflow file. A fix to
  `release.yml` therefore needs a new tag. If the crate is already published,
  that means a new version.
- If the draft was deleted by hand, choose "Re-run all jobs". Re-running only the
  failed jobs can end with `publish-release` creating a public release without
  notes or assets.
- "Re-run all jobs" writes the release notes again from the changelog, so notes
  edited by hand on GitHub are lost. It also builds the archives again and
  replaces those of the release, even if it is already public.
- GitHub allows re-runs for 30 days.

#### crates.io has this version with other files

`publish-crates` then stops with this error:

> embedded-charts X.Y.Z on crates.io names this commit but has other files

The crate on crates.io says it was built from your commit, but its files differ
from what the workflow packaged. The log lists the differences. Nothing was
uploaded, and the draft stays a draft. To see the differences yourself, with no
uncommitted changes:

```bash
git switch --detach vX.Y.Z
cargo package --no-verify --locked
dir=$(mktemp -d)
mkdir "$dir/published" "$dir/here"
curl -sSfL -o "$dir/published.crate" https://static.crates.io/crates/embedded-charts/embedded-charts-X.Y.Z.crate
tar -xzf "$dir/published.crate" -C "$dir/published"
tar -xzf target/package/embedded-charts-X.Y.Z.crate -C "$dir/here"
diff -r --no-dereference "$dir/published" "$dir/here"
```

Do not build or run the downloaded files.

- Only the generated `Cargo.toml` or `Cargo.lock` differs: a newer cargo may be
  the cause. Read every difference. A changed dependency, feature or build script
  is not such a cause. If all is harmless, publish the draft by hand. Then check
  yourself that a new project can use the crate, because `post-release-check`
  did not run.
- Anything else differs: somebody else published it. Revoke the token on
  crates.io, yank the version, delete the draft and release a new version. Find
  out how the token got out before you store a new one.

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