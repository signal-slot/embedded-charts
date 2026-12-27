//! On `target_os = "none"` the emulated image, else the host replay.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image;

/// `interrupts <output of the image>`: read how many samples each frame had,
/// take exactly as many, and print the lines that the image should have
/// printed. Nothing but the counts comes from the target.
#[cfg(not(target_os = "none"))]
fn main() {
    use interrupts::{write_end, write_start, Samples, Scene, FIRST_SAMPLES, FRAMES};

    /// More than a run can take before its time limit; keeps a corrupt count
    /// from running for hours.
    const MOST_SAMPLES: u32 = 1_000_000;

    let path = std::env::args_os().nth(1).expect("the image's output file");
    let target = std::fs::read(path).expect("read the image's output");
    let target = String::from_utf8_lossy(&target);

    let mut out = String::new();
    let (mut samples, mut scene) = (Samples::new(), Box::new(Scene::new()));
    write_start(&mut out).unwrap();
    for n in 1..=FRAMES {
        let prefix = format!("FRAME n={n} samples=");
        let count = target.lines().find_map(|l| {
            l.strip_prefix(&prefix)?
                .split(' ')
                .next()?
                .parse::<u32>()
                .ok()
        });
        // At least one new sample per frame, as the image waits for one.
        let least = FIRST_SAMPLES.max(samples.taken() + 1);
        match count {
            Some(count) if (least..=MOST_SAMPLES).contains(&count) => {
                while samples.taken() < count {
                    samples.take();
                }
                scene.copy(&samples);
                scene.draw();
                scene.write_line(n, &mut out).unwrap();
            }
            Some(count) => {
                out += &format!("FRAME n={n} impossible count {count}, expected {least} or more\n");
            }
            None => out += &format!("FRAME n={n} missing in the image's output\n"),
        }
    }
    write_end(&mut out).unwrap();
    print!("{out}");
}
