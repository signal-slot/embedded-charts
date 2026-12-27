//! `src/examples.rs` must stay a copy of the two board examples.

const COPY: &str = include_str!("../src/examples.rs");
const STM32: &str = include_str!("../../../../examples/boards/stm32f4-ssd1306/src/main.rs");
const RP2040: &str = include_str!("../../../../examples/boards/rp2040-st7789/src/main.rs");

/// The text without comments and white space. The copy borrows its display and
/// timer from its caller, so `&mut` before them does not count.
fn normalised(text: &str) -> String {
    text.lines()
        .map(|line| line.split("//").next().unwrap())
        .flat_map(str::split_whitespace)
        .collect::<String>()
        .replace("&mutdisplay)", "display)")
}

/// The statements of the example between two texts, without what stands for
/// the board: what the copy must contain, in this order.
fn compare(example: &str, first: &str, last: &str, copy: &str, left_out: &[&str]) {
    let example = normalised(example);
    let start = example.find(first).expect("first statement");
    let end = start + example[start..].find(last).expect("last statement");
    let mut rest = normalised(copy);
    let mut found = 0;
    for statement in example[start..end].split_inclusive([';', '{', '}']) {
        if left_out.contains(&statement) {
            continue;
        }
        let at = rest
            .find(statement)
            .unwrap_or_else(|| panic!("not in src/examples.rs, or in another order: {statement}"));
        rest.drain(..at + statement.len());
        found += 1;
    }
    assert!(found > 0, "nothing compared");
}

/// The part of the copy from one function on.
fn function(name: &str) -> &'static str {
    &COPY[COPY.find(&format!("pub fn {name}")).expect("function")..]
}

#[test]
fn ssd1306_example_is_copied() {
    compare(
        STM32,
        "letinterface=",
        "letviewport=",
        function("ssd1306_display"),
        &[],
    );
    compare(
        STM32,
        "letviewport=",
        "delay.delay_ms(2000u32);}}",
        function("ssd1306_charts"),
        &[
            "loop{",
            "display.flush().unwrap();",
            "delay.delay_ms(2000u32);",
        ],
    );
}

#[test]
fn st7789_example_is_copied() {
    // In the copy the buffer is a parameter and the display is returned.
    let driver = normalised(RP2040);
    assert!(
        driver.contains("letmutbuffer=[0u8;512];letdi=SpiInterface::new(spi_dev,dc,&mutbuffer);")
    );
    assert!(COPY.contains("buffer: &'a mut [u8; 512]"));
    compare(
        &RP2040.replace("let mut display = Builder", "Builder"),
        "Builder::new(",
        "display.clear(",
        &function("st7789_display").replacen(".unwrap()\n}", ".unwrap();\n}", 1),
        &[],
    );
    compare(
        RP2040,
        "display.clear(",
        "loop{",
        function("st7789_charts"),
        &[],
    );
}

/// The same driver versions as in the examples' lock files.
#[test]
fn driver_versions() {
    let version = |lock: &str, name: &str| {
        let entry = format!("name = \"{name}\"\nversion = \"");
        let rest = &lock[lock.find(&entry).expect("package") + entry.len()..];
        rest[..rest.find('"').unwrap()].to_owned()
    };
    let ours = include_str!("../Cargo.lock");
    let stm32 = include_str!("../../../../examples/boards/stm32f4-ssd1306/Cargo.lock");
    let rp2040 = include_str!("../../../../examples/boards/rp2040-st7789/Cargo.lock");
    for (name, example) in [
        ("ssd1306", stm32),
        ("display-interface-i2c", stm32),
        ("mipidsi", rp2040),
    ] {
        assert_eq!(version(ours, name), version(example, name), "{name}");
    }
}
