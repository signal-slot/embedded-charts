//! Firmware whose size matters only; see `data_cost::size::median`.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

data_cost::image!(data_cost::size::median);
