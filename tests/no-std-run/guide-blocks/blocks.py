"""Helper of check.sh: turns the guides' Rust blocks into crates, reports the builds.

blocks.py extract TREE LIST WORK   one package per feature set, one crate per block
blocks.py report WORK              print a line per block; exit 1 if one failed
"""

import json
import pathlib
import re
import struct
import sys

GUIDES = ["README.md", "docs/DISPLAYS.md", "docs/MIGRATION.md", "src/lib.rs"]

# For a block that blocks.list does not name.
DEFAULT_FEATURES = (
    "basic-charts,advanced-charts,heatmap,box-plot,error-bars,interaction,"
    "animations,color-support,anti-aliasing"
)

# For a guide whose blocks are fragments: what its text says is there, put in
# front of every block. The block then becomes a braced expression, so it may
# end without `;`. The imports are globs because a block is built with its own
# features only, and a named import of a gated item would not resolve.
PREAMBLES = {
    # "`display` is your draw target and `data` is your series", on a
    # monochrome display; the gauge also takes a `value`.
    "docs/DISPLAYS.md": """use ::embedded_charts::{axes::*, chart::*, data::*, grid::*, style::*};
use ::embedded_graphics::{
    pixelcolor::BinaryColor::{self, Off, On},
    prelude::*,
    primitives::Rectangle,
};

struct Screen;

impl OriginDimensions for Screen {
    fn size(&self) -> Size {
        Size::new(128, 64)
    }
}

impl DrawTarget for Screen {
    type Color = BinaryColor;
    type Error = ::core::convert::Infallible;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for pixel in pixels {
            ::core::hint::black_box(pixel);
        }
        Ok(())
    }
}

let display = &mut Screen;
let value: f32 = ::core::hint::black_box(21.5);
let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
series.push(Point2D::new(0.0, value))?;
series.push(Point2D::new(1.0, value))?;
let data = &series;""",
}

# Words that leave a fence a Rust block for rustdoc, as does no word at all.
RUST_WORDS = re.compile(
    r"rust|rs|no_run|ignore(-.*)?|should_panic|compile_fail|test_harness|"
    r"standalone_crate|edition\d+|e\d{4}"
)

MANIFEST = """[package]
name = "guide-blocks-{group}"
version = "0.0.0"
edition = "2021"
publish = false
autobins = false

[dependencies]
embedded-charts = {{ path = {tree}, default-features = false, features = [{features}] }}
embedded-graphics = {{ version = "0.8", default-features = false }}

[profile.dev]
panic = "abort"
debug = false
incremental = false

[workspace]
"""

# The block is the start of a function body: that is the wrapping function its
# statements need, and `use` and `fn` may stand there too.
CRATE = """#![no_std]
#![no_main]
#![allow(warnings)]

pub struct Display;

impl ::embedded_graphics::geometry::OriginDimensions for Display {{
    fn size(&self) -> ::embedded_graphics::geometry::Size {{
        ::embedded_graphics::geometry::Size::new(320, 240)
    }}
}}

impl ::embedded_graphics::draw_target::DrawTarget for Display {{
    type Color = ::embedded_graphics::pixelcolor::Rgb565;
    type Error = ::core::convert::Infallible;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = ::embedded_graphics::Pixel<Self::Color>>,
    {{
        for pixel in pixels {{
            ::core::hint::black_box(pixel);
        }}
        Ok(())
    }}
}}

#[panic_handler]
fn panic(_: &::core::panic::PanicInfo) -> ! {{
    loop {{}}
}}

#[no_mangle]
pub extern "C" fn _start() -> ! {{
    let _ = ::core::hint::black_box(guide_block(Display));
    loop {{}}
}}

fn guide_block(mut display: Display) -> Result<(), ::embedded_charts::error::ChartError> {{
{before}
// ---- the block, as a reader sees it
{code}
// ---- end of the block
{after}
{call}
{tail}
}}
"""


def fail(message):
    print(f"error: {message}", file=sys.stderr)
    sys.exit(2)


def guide_lines(tree, name):
    """(line number, text) of a guide; for lib.rs its `//!` lines without the marker."""
    lines = (tree / name).read_text(encoding="utf-8").splitlines()
    numbered = list(enumerate(lines, 1))
    if name.endswith(".rs"):
        return [
            (n, re.sub(r"^//! ?", "", line))
            for n, line in numbered
            if line.startswith("//!")
        ]
    return numbered


def visible(name, code):
    """rustdoc hides `# ` lines and shows `##` as `#`; Markdown shows every line."""
    if not name.endswith(".rs"):
        return code
    shown = []
    for line in code:
        text = line.strip()
        if text == "#" or text.startswith("# "):
            continue
        shown.append(line.replace("##", "#", 1) if text.startswith("##") else line)
    return shown


def blocks(tree, name):
    """Every Rust block: line of its fence, heading, number below it, marker, code."""
    found, count = [], 0
    heading, above, fence = "", "", None
    for number, line in guide_lines(tree, name):
        if fence is None:
            opening = re.match(r"^([ \t]*)(`{3,}|~{3,})([^`]*)$", line)
            title = re.match(r"^#{1,6} +(.*?)[ #]*$", line)
            if opening:
                words = [w for w in re.split(r"[\s,{}.]+", opening[3].lower()) if w]
                rust = "rust" in words or all(RUST_WORDS.fullmatch(w) for w in words)
                fence, start, code = (opening[1], opening[2]), number, []
            elif title:
                heading, count = title[1], 0
            if line.strip() and not opening:
                above = line.strip()
        elif re.fullmatch(r"[ \t]*" + re.escape(fence[1]) + fence[1][0] + r"*[ \t]*", line):
            if rust:
                count += 1
                found.append((start, heading, count, above, visible(name, code)))
            fence, above = None, ""
        else:
            code.append(line.removeprefix(fence[0]))
    if fence is not None:
        fail(f"{name}:{start}: the code block has no end")
    if not found:
        fail(f"{name}: no Rust block found")
    return found


def read_list(path):
    entries = {}
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        fields = [f.strip() for f in line.split("|", 4)]
        if len(fields) != 5 or not fields[2].isdigit() or fields[0] not in GUIDES:
            fail(f"{path.name}:{number}: not `guide | heading | n | features | call`")
        key = (fields[0], fields[1], int(fields[2]))
        if key in entries:
            fail(f"{path.name}:{number}: second entry for the same block")
        entries[key] = (fields[3], "" if fields[4] == "-" else fields[4])
    return entries


def crate(name, code, call):
    before, after = "", ""
    if name in PREAMBLES:
        before = PREAMBLES[name] + "\nlet _ = ::core::hint::black_box({"
        after = "});"
    last = next((line.strip() for line in reversed(code) if line.strip()), "")
    tail = "" if last == "Ok(())" and not call and not after else "Ok(())"
    return CRATE.format(
        before=before, code="\n".join(code), after=after, call=call, tail=tail
    )


def extract(tree, list_path, work):
    entries, plan, groups = read_list(list_path), [], {}
    for name in GUIDES:
        for line, heading, n, above, code in blocks(tree, name):
            entry = entries.pop((name, heading, n), None)
            features, call = entry or (DEFAULT_FEATURES, "")
            row = {"file": name, "line": line, "note": "" if entry else "not in blocks.list"}
            plan.append(row)
            if features == "BEFORE":
                row["result"] = "left out" if above == "Before:" else "FAILED"
                row["note"] = (
                    "shows removed API"
                    if above == "Before:"
                    else "listed as BEFORE, but the line above is not `Before:`"
                )
                continue
            features = "no_std" if features == "-" else "no_std," + features
            row["group"] = groups.setdefault(features, f"g{len(groups)}")
            row["bin"] = re.sub(r"\W", "_", f"{name}_{line}").lower()
            row["features"] = features
            source = work / row["group"] / "src" / f"{row['bin']}.rs"
            source.parent.mkdir(parents=True, exist_ok=True)
            source.write_text(crate(name, code, call), encoding="utf-8")
    for name, heading, n in entries:
        note = f"blocks.list names block {n} under '{heading}', which does not exist"
        plan.append({"file": name, "line": 0, "result": "FAILED", "note": note})
    lock = (tree / "Cargo.lock").read_text(encoding="utf-8")
    for features, group in groups.items():
        quoted = ", ".join(json.dumps(f) for f in features.split(","))
        manifest = MANIFEST.format(
            group=group, tree=json.dumps(str(tree)), features=quoted
        )
        for row in plan:
            if row.get("group") == group:
                manifest += f'\n[[bin]]\nname = "{row["bin"]}"\npath = "src/{row["bin"]}.rs"\n'
        (work / group / "Cargo.toml").write_text(manifest, encoding="utf-8")
        # The library's own versions; cargo drops what the blocks do not need.
        (work / group / "Cargo.lock").write_text(lock, encoding="utf-8")
        print(group)
    (work / "plan.json").write_text(json.dumps(plan), encoding="utf-8")


def has_code(path):
    """Whether a 32-bit little-endian ELF file has code to load.

    Without an entry point the linker drops everything, so a block that needs an
    allocator would link too.
    """
    data = path.read_bytes()
    if data[:6] != b"\x7fELF\x01\x01":
        return False
    (table,) = struct.unpack_from("<I", data, 28)
    size, count = struct.unpack_from("<HH", data, 42)
    for i in range(count):
        kind, _, _, _, file_size, _, flags = struct.unpack_from("<7I", data, table + i * size)
        # PT_LOAD and PF_X
        if kind == 1 and flags & 1 and file_size > 0:
            return True
    return False


def report(work):
    plan = json.loads((work / "plan.json").read_text(encoding="utf-8"))
    linked, empty, errors = set(), set(), {}
    for group in {row["group"] for row in plan if "group" in row}:
        for line in (work / f"{group}.json").read_text(encoding="utf-8").splitlines():
            if not line.startswith("{"):
                continue
            message = json.loads(line)
            target = (group, message.get("target", {}).get("name"))
            if message["reason"] == "compiler-artifact" and message.get("executable"):
                executable = pathlib.Path(message["executable"])
                if executable.is_file():
                    (linked if has_code(executable) else empty).add(target)
            elif message["reason"] == "compiler-message":
                if message["message"]["level"].startswith("error"):
                    errors.setdefault(target, message["message"])
    counts = {"ok": 0, "FAILED": 0, "left out": 0}
    broken_run = False
    for row in plan:
        if "group" in row:
            target = (row["group"], row["bin"])
            row["result"] = "ok" if target in linked else "FAILED"
            if row["result"] == "FAILED":
                error = errors.get(target)
                broken_run |= error is None and target not in empty
                reason = "the image has no code" if target in empty else "was not built"
                reason = error["message"].splitlines()[0] if error else reason
                row["note"] = "; ".join(filter(None, [reason, row["note"]]))
                if error:
                    log = work / "errors.txt"
                    with log.open("a", encoding="utf-8") as out:
                        out.write(f"--- {row['file']}:{row['line']}\n{error['rendered']}\n")
        counts[row["result"]] += 1
        place = f"{row['file']}:{row['line']}" if row["line"] else row["file"]
        note = row["note"] or row.get("features", "")
        print(f"{row['result']:<9} {place:<24} {note}")
    print(
        f"\n{len(plan)} entries: {counts['ok']} ok, {counts['FAILED']} failed, "
        f"{counts['left out']} left out"
    )
    if broken_run:
        for (group, name), error in errors.items():
            if not any((r.get("group"), r.get("bin")) == (group, name) for r in plan):
                print(error["rendered"], file=sys.stderr)
        fail("a block was not built, and not because of an error in the block")
    sys.exit(1 if counts["FAILED"] else 0)


if __name__ == "__main__":
    command, *paths = sys.argv[1:]
    paths = [pathlib.Path(p) for p in paths]
    {"extract": extract, "report": report}[command](*paths)
