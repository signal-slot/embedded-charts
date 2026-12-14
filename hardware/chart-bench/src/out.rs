//! Output without `core::fmt`: integers and hex written by hand.

/// Where result lines go (RTT, a UART, a host buffer).
pub trait Sink {
    /// Writes all of `bytes`.
    fn write(&mut self, bytes: &[u8]);
}

/// Writes `v` in decimal (no `core::fmt`).
pub fn write_dec<S: Sink + ?Sized>(sink: &mut S, mut v: u64) {
    let mut buf = [0u8; 20];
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

pub(crate) use write_dec as dec;
pub(crate) use write_hex8 as hex8;

/// Writes `v` as 8 lowercase hex digits.
pub fn write_hex8<S: Sink + ?Sized>(sink: &mut S, v: u32) {
    let mut buf = [0u8; 8];
    for (i, b) in buf.iter_mut().enumerate() {
        let nibble = (v >> (28 - 4 * i)) & 0xF;
        *b = b"0123456789abcdef"[nibble as usize];
    }
    sink.write(&buf);
}

/// Writes `v` in decimal, or `-` for `None`.
pub(crate) fn dec_or_dash<S: Sink + ?Sized>(sink: &mut S, v: Option<u64>) {
    match v {
        Some(v) => dec(sink, v),
        None => sink.write(b"-"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Sink for Vec<u8> {
        fn write(&mut self, bytes: &[u8]) {
            self.extend_from_slice(bytes);
        }
    }

    #[test]
    fn decimal_and_hex() {
        let mut s = Vec::new();
        dec(&mut s, 0);
        s.push(b' ');
        dec(&mut s, 1234567890);
        s.push(b' ');
        dec(&mut s, u64::MAX);
        s.push(b' ');
        hex8(&mut s, 0x0123_abcd);
        s.push(b' ');
        hex8(&mut s, 0);
        s.push(b' ');
        dec_or_dash(&mut s, None);
        assert_eq!(
            s,
            b"0 1234567890 18446744073709551615 0123abcd 00000000 -".to_vec()
        );
    }
}
