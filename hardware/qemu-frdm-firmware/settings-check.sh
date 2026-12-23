#!/usr/bin/env bash
# Compares the build settings of this crate with those of ../frdm-mcxa153. Both
# build the same main.rs from their own manifest, lock file and flags: if these
# drift, check.sh tests another program than the one that is flashed.
#
# Exit status: 0 no difference; 1 a difference (one DIFF line each), or a file
# that cannot be read or a lock file that cargo finds out of date; 2 a tool is
# missing, or wrong usage.
#
# Needs: cargo, python3 3.11 or later.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

missing() {
    echo "settings-check.sh: $* not found" >&2
    exit 2
}

if [ "$#" -ne 0 ]; then
    echo "usage: settings-check.sh" >&2
    exit 2
fi
for tool in cargo python3; do
    command -v "$tool" >/dev/null || missing "$tool"
done
python3 -I -c 'import tomllib' 2>/dev/null || missing "python3 3.11 or later (tomllib)"

python3 -I - "$here/../frdm-mcxa153" "$here" <<'PY'
import json
import os
import re
import subprocess
import sys
import tomllib

# The allowed differences. Everything else that is compared must be equal.
# The dependency that is replaced on purpose: here it is the semihosting
# stand-in in rtt-target/. Its declaration and its lock source may differ; its
# locked version may not.
REPLACED = "rtt-target"
# A key of [target.*] in .cargo/config.toml: check.sh starts QEMU itself.
CONFIG_KEYS_IGNORED = {"runner"}
# Also allowed, by what is compared:
# - packages in only one Cargo.lock: the stand-in and the real rtt-target have
#   their own dependencies;
# - ORIGIN in memory.x: the AN505's memory is at other addresses;
# - the package name, description and [[bin]] table: they are not compared.

firmware, emulator = sys.argv[1:]
differences = 0


def differ(what):
    global differences
    differences += 1
    print(f"DIFF {what}")


def compare(where, a, b):
    """One DIFF line for each key whose value differs."""
    for key in sorted(a.keys() | b.keys()):
        x, y = a.get(key, "nothing"), b.get(key, "nothing")
        if x != y:
            differ(f"{where} {key}: firmware {x}, emulator {y}")


def flatten(table, prefix=""):
    flat = {}
    for key, value in table.items():
        if isinstance(value, dict):
            flat.update(flatten(value, f"{prefix}{key}."))
        else:
            flat[prefix + key] = value
    return flat


def read(crate, name):
    with open(os.path.join(crate, name), "rb") as file:
        return file.read()


def toml(crate, name):
    return tomllib.loads(read(crate, name).decode())


def profile(crate):
    return flatten(toml(crate, "Cargo.toml").get("profile", {}).get("release", {}))


def config(crate):
    table = toml(crate, os.path.join(".cargo", "config.toml"))
    for target in table.get("target", {}).values():
        for key in CONFIG_KEYS_IGNORED:
            target.pop(key, None)
    return flatten(table)


def locked(crate):
    packages = {}
    for package in toml(crate, "Cargo.lock")["package"]:
        version = package["version"]
        if "source" in package and package["name"] != REPLACED:
            version += f" ({package['source']})"
        packages.setdefault(package["name"], []).append(version)
    return {name: ", ".join(sorted(v)) for name, v in packages.items()}


def memory(crate):
    text = re.sub(r"/\*.*?\*/", "", read(crate, "memory.x").decode(), flags=re.S)
    lengths = {}
    for region in ("FLASH", "RAM"):
        found = re.search(
            rf"\b{region}\b[^:\n]*:[^\n]*?\bLENGTH\s*=\s*([^,\n}}]+)", text
        )
        if not found:
            differ(f"memory.x: no {region} length in {crate}/memory.x")
            continue
        value = found.group(1).strip()
        number = re.fullmatch(r"(0x[0-9a-fA-F]+|[0-9]+)([KM]?)", value)
        if number:
            unit = {"": 1, "K": 1024, "M": 1024 * 1024}[number.group(2)]
            value = int(number.group(1), 0) * unit
        lengths[region] = value
    return lengths


def cargo_metadata(crate, *arguments):
    return subprocess.run(
        ["cargo", "metadata", "--format-version", "1", *arguments],
        cwd=crate, capture_output=True, text=True,
    )


def declared(crate, side):
    """The crate's package as its manifest declares it, or None."""
    # --no-deps resolves nothing: it works with an out-of-date lock file too.
    run = cargo_metadata(crate, "--no-deps")
    if run.returncode != 0:
        differ(f"cargo metadata fails for the {side} crate:")
        print(run.stderr.rstrip())
        return None
    # The stand-in is a workspace member too: take the crate's own package.
    manifest = os.path.realpath(os.path.join(crate, "Cargo.toml"))
    packages = json.loads(run.stdout)["packages"]
    return next(p for p in packages if p["manifest_path"] == manifest)


def check_lock(crate, side):
    run = cargo_metadata(
        crate, "--locked", "--filter-platform", "thumbv8m.main-none-eabi"
    )
    if run.returncode != 0:
        differ(f"cargo metadata --locked fails for the {side} crate:")
        print(run.stderr.rstrip())


def dependencies(package, crate):
    result = {}
    for dep in package["dependencies"]:
        if dep["name"] == REPLACED:
            continue
        name = dep["rename"] or dep["name"]
        if dep["kind"]:
            name += f" ({dep['kind']})"
        if dep["target"]:
            name += f" ({dep['target']})"
        result[f"{name} package"] = dep["name"]
        result[f"{name} version"] = dep["req"]
        result[f"{name} features"] = sorted(dep["features"])
        result[f"{name} default-features"] = dep["uses_default_features"]
        result[f"{name} optional"] = dep["optional"]
        if dep.get("path"):
            result[f"{name} path"] = os.path.relpath(dep["path"], os.path.realpath(crate))
        else:
            result[f"{name} source"] = dep["source"]
    return result


try:
    compare("[profile.release]", profile(firmware), profile(emulator))
    compare(".cargo/config.toml", config(firmware), config(emulator))
    if read(firmware, "build.rs") != read(emulator, "build.rs"):
        differ("build.rs: the two files are not the same")
    a, b = locked(firmware), locked(emulator)
    shared = a.keys() & b.keys()
    compare("Cargo.lock", {n: a[n] for n in shared}, {n: b[n] for n in shared})
    compare("memory.x length of", memory(firmware), memory(emulator))

    a = declared(firmware, "firmware")
    b = declared(emulator, "emulator")
    if a and b:
        compare("dependency", dependencies(a, firmware), dependencies(b, emulator))
        compare(
            "[features]",
            {name: sorted(v) for name, v in a["features"].items()},
            {name: sorted(v) for name, v in b["features"].items()},
        )
    check_lock(firmware, "firmware")
    check_lock(emulator, "emulator")
except (OSError, ValueError, KeyError) as error:
    differ(f"cannot compare: {error!r}")

if differences:
    print(f"== {differences} difference(s) in the build settings, see README.md", file=sys.stderr)
    sys.exit(1)
print("== build settings match the firmware's")
PY
