use std::path::PathBuf;

fn out_dir() -> PathBuf {
    let base = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    base.join(format!("camera-ref-test-{}", std::process::id()))
}

fn load(p: &std::path::Path) -> (u32, u32, Vec<u8>) {
    let dec = png::Decoder::new(std::fs::File::open(p).unwrap());
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgb);
    (info.width, info.height, buf)
}

fn lit(buf: &[u8], x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
    let mut n = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * 320 + x) * 3) as usize;
            if buf[i..i + 3] != [0, 0, 0] {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn renders_all_frames() {
    let dir = out_dir();
    let frames = camera_ref::render_all(&dir).unwrap();
    let names: Vec<_> = frames.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(
        names,
        ["boot", "line", "bar", "pie", "k_sqrt", "k_sin", "k_cos", "k_line", "k_rect"]
    );
    for (name, _, path) in &frames {
        assert!(path.exists(), "{name}");
        let (w, h, buf) = load(path);
        assert_eq!((w, h), (320, 240), "{name}");
        // The label strip always has white text.
        assert!(lit(&buf, 0, 0, 320, 16) > 20, "{name} label");
        let total = lit(&buf, 0, 16, 320, 240);
        match name.as_str() {
            "line" | "bar" | "pie" => {
                let vps: &[(u32, u32, u32, u32)] = match name.as_str() {
                    "line" => &[(8, 16, 312, 112)],
                    "bar" => &[(8, 124, 156, 232)],
                    _ => &[(164, 124, 312, 232)],
                };
                let inside: usize = vps.iter().map(|v| lit(&buf, v.0, v.1, v.2, v.3)).sum();
                assert!(inside > 100, "{name} has no chart pixels");
                assert_eq!(inside, total, "{name} draws outside its viewport");
            }
            _ => assert_eq!(total, 0, "{name} must be black below the strip"),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
