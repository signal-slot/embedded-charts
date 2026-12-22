//! The build stops with the file and the marker when the firmware sources no
//! longer contain what is cut out of them.

#[path = "../src/extract.rs"]
mod extract;

use extract::*;

#[test]
fn missing_markers_name_the_file_and_the_marker() {
    for (source, marker) in [("", FRDM_START), (FRDM_START, FRDM_END)] {
        let e = frdm(source).unwrap_err();
        assert!(e.contains(FRDM_FILE) && e.contains(marker), "{e}");
    }
    let e = m5("//! doc\n").unwrap_err();
    assert!(e.contains(M5_FILE) && e.contains(M5_IMPORT), "{e}");
}
