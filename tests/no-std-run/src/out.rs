//! Output without `core::fmt`.

/// Where the output goes: stdout on the host, semihosting or a UART on a
/// target.
pub trait Sink {
    /// Writes all of `bytes`.
    fn write(&mut self, bytes: &[u8]);
}

/// Writes `v` in decimal.
pub fn write_dec<S: Sink + ?Sized>(sink: &mut S, mut v: u32) {
    let mut buf = [0u8; 10];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    sink.write(&buf[i..]);
}

/// Writes `v` as 8 lowercase hex digits.
pub fn write_hex8<S: Sink + ?Sized>(sink: &mut S, v: u32) {
    let mut buf = [0u8; 8];
    for (i, b) in buf.iter_mut().enumerate() {
        *b = b"0123456789abcdef"[((v >> (28 - 4 * i)) & 0xF) as usize];
    }
    sink.write(&buf);
}

#[cfg(test)]
impl Sink for Vec<u8> {
    fn write(&mut self, bytes: &[u8]) {
        self.extend_from_slice(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_core_fmt() {
        for v in [0, 9, 10, 1_234_567_890, 0x0123_abcd, u32::MAX] {
            let mut s = Vec::new();
            write_dec(&mut s, v);
            s.push(b' ');
            write_hex8(&mut s, v);
            assert_eq!(String::from_utf8(s).unwrap(), format!("{v} {v:08x}"));
        }
    }
}
