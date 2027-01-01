//! The firmware of `../frdm-mcxa153`, compiled from the copy that `build.rs`
//! makes: only the register access of `shield/mcu.rs` differs.
#![no_std]
#![no_main]
// The firmware's own `#![no_std]` and `#![no_main]` are in a module here, and
// its `read_volatile`/`write_volatile` import is no longer used.
#![allow(unused_attributes, unused_imports)]

include!(concat!(env!("OUT_DIR"), "/firmware.rs"));
