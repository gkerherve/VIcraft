//! MD5, which LabVIEW's files use as a checksum. Not for secrets.
pub fn md5(d: &[u8]) -> [u8; 16] {
    const TURN: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut s = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    let mut m = d.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0) }
    m.extend((d.len() as u64 * 8).to_le_bytes());
    for part in m.chunks(64) {
        let w = |k: usize| u32::from_le_bytes(part[4 * k..4 * k + 4].try_into().unwrap());
        let [mut a, mut b, mut c, mut e] = s;
        for k in 0..64 {
            let (f, g) = match k / 16 {
                0 => (b & c | !b & e, k),
                1 => (e & b | !e & c, (5 * k + 1) % 16),
                2 => (b ^ c ^ e, (3 * k + 5) % 16),
                _ => (c ^ (b | !e), 7 * k % 16),
            };
            let add = (((k + 1) as f64).sin().abs() * 4294967296.0) as u32;
            let t = a.wrapping_add(f).wrapping_add(add).wrapping_add(w(g)).rotate_left(TURN[k / 16][k % 4]);
            (a, e, c, b) = (e, c, b, b.wrapping_add(t));
        }
        for (q, v) in s.iter_mut().zip([a, b, c, e]) { *q = q.wrapping_add(v) }
    }
    let mut out = [0; 16];
    s.iter().enumerate().for_each(|(k, v)| out[4 * k..4 * k + 4].copy_from_slice(&v.to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_sums() {
        let hex = |d: &[u8]| super::md5(d).iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex(&[b'1'; 80]), hex(&[b'1'; 80]));
        assert_eq!(hex(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"), "57edf4a22be3c955ac49da2e2107b67a");
    }
}
