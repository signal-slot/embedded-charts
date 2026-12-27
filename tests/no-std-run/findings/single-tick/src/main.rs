//! On the host: `pictures [--show]` or `survey`. As an image for QEMU
//! mps2-an385: the pictures.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(not(target_os = "none"))]
mod survey;

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};

    use cortex_m_semihosting::{debug, hio};

    struct Out;

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut out = hio::hstdout().map_err(|_| fmt::Error)?;
            out.write_all(s.as_bytes()).map_err(|_| fmt::Error)
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let done = single_tick::backend(&mut Out)
            .and_then(|()| single_tick::pictures(&mut Out, |_, _| {}));
        exit(done.is_ok())
    }

    fn exit(success: bool) -> ! {
        debug::exit(if success {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {
            cortex_m::asm::nop();
        }
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        let _ = writeln!(Out, "{info}");
        exit(false)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

#[cfg(not(target_os = "none"))]
fn main() -> std::fmt::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut out = String::new();
    match args[..] {
        ["pictures"] => {
            single_tick::backend(&mut out)?;
            single_tick::pictures(&mut out, |_, _| {})?;
        }
        ["pictures", "--show"] => single_tick::pictures(&mut out, |name, frame| {
            println!("{name}\n{frame}");
        })?,
        ["survey"] => {
            use std::io::Write;
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            survey::write(&mut out)
                .and_then(|()| out.flush())
                .expect("stdout");
        }
        _ => {
            eprintln!("usage: single-tick pictures [--show] | survey");
            std::process::exit(2);
        }
    }
    print!("{out}");
    Ok(())
}
