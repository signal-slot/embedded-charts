# Security policy

## Supported versions

Security fixes go into the latest release of `embedded-charts` on [crates.io](https://crates.io/crates/embedded-charts). Older releases are not patched, so upgrade to the latest release to get a fix.

Version numbers follow [docs/POLICY.md](../docs/POLICY.md): before 1.0, a minor release (`0.x.0`) may contain breaking changes, so upgrading to get a fix may need changes to your code. [docs/CHANGELOG.md](../docs/CHANGELOG.md) lists them.

## What to report

`embedded-charts` draws charts, often on microcontrollers, where a panic or a hang can stop the whole device. If the data you plot comes from somewhere you do not trust (a sensor, a radio link, a serial port, a file or the network), please report as a security problem:

- a panic caused by that data, including an arithmetic overflow or an out-of-bounds index
- an endless loop, or a draw or data operation that for practical purposes never finishes, caused by that data

The crate denies `unsafe` code in its own source (`#![deny(unsafe_code)]` in `src/lib.rs`). That does not cover its dependencies, so please also report memory corruption or other undefined behaviour that you can reach through this crate's API. A vulnerability in a dependency itself belongs to that project; tell us as well if `embedded-charts` should require a fixed version of it.

Other bugs, such as a chart that is drawn wrongly, can go to the public [issue tracker](https://github.com/signal-slot/embedded-charts/issues).

If you are not sure whether something is a security problem, report it privately.

## How to report

Please do not put the details of a vulnerability in a public issue, pull request or discussion.

Use GitHub's private vulnerability reporting: open the repository's [Security tab](https://github.com/signal-slot/embedded-charts/security) and choose **Report a vulnerability**.

If that button is not there, [open a public issue](https://github.com/signal-slot/embedded-charts/issues/new) that only asks the maintainers for a private way to contact them. Do not say what the problem is or how to trigger it.

## What to include

- the `embedded-charts` version or commit
- the enabled Cargo features, including the maths backend, and whether default features are off
- the target (for example `thumbv6m-none-eabi`), the Rust version and the build profile (debug or release)
- the smallest code and input data that show the problem, with the exact values
- what happens (panic message and location, hang, or other effect) and what you expected
- where the untrusted data comes from in your use, and what an attacker could achieve
- a suggested fix, if you have one
