//! The image without a chart. The other sizes are counted above this one.
#![no_std]
#![no_main]

#[cortex_m_rt::entry]
fn main() -> ! {
    chart_size::show("empty", |_| true);
    chart_size::done()
}
