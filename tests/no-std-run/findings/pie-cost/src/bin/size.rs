//! A firmware that draws one pie and nothing else, for the image size.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg(not(target_os = "none"))]
fn main() {}

#[cfg(target_os = "none")]
#[cortex_m_rt::entry]
fn main() -> ! {
    let pie = pie_cost::Pie::measured(core::hint::black_box(5));
    core::hint::black_box(pie.draw(pie_cost::whole(), &mut pie_cost::Nothing));
    loop {
        cortex_m::asm::nop();
    }
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        cortex_m::asm::nop();
    }
}
