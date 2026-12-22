//! The chart scenarios (`line`, `bar`, `pie`): chart-bench's standard set,
//! drawn here by the code its host reference (examples/reference.rs) uses.

use crate::Board;
use chart_bench::{
    run_command, FrameBuffer, NoProbe, NullTarget, Sink, FRDM_MCXA153, M5STACK_CORE_BASIC,
};

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// The name of each chart scenario and the fields its line in the switch
/// protocol must show: `fnv` and `lit` of the frame on the FRDM; on the M5
/// `fnv` is chart-bench's draw-stream checksum `draw`.
pub fn expected(board: Board) -> Vec<(String, String)> {
    let mut out = Out(Vec::new());
    match board {
        Board::Frdm => run_command(
            b"std",
            &FRDM_MCXA153,
            &mut FrameBuffer::new(),
            &mut NoProbe,
            &mut out,
        ),
        Board::M5 => run_command(
            b"std",
            &M5STACK_CORE_BASIC,
            &mut NullTarget,
            &mut NoProbe,
            &mut out,
        ),
    }
    let text = String::from_utf8(out.0).expect("chart-bench writes ASCII");
    text.lines()
        .filter(|line| line.starts_with("RUN "))
        .map(|line| {
            let field = |key: &str| {
                line.split(' ')
                    .find_map(|t| t.strip_prefix(key)?.strip_prefix('='))
                    .expect("a chart-bench field")
            };
            assert_eq!(field("ok"), "1", "chart-bench: {line}");
            let value = match board {
                Board::Frdm => format!("fnv={} lit={}", field("fnv"), field("lit")),
                Board::M5 => format!("fnv={}", field("draw")),
            };
            (field("kind").to_string(), value)
        })
        .collect()
}
