//! The bytes of the GPU buffers: every instance and vertex is a row of floats, written in the
//! shaders' order as little-endian bytes.

/// Appends `floats` to `out` as little-endian bytes. The row is a fixed array: the copy unrolls
/// into plain stores, where an iterator chained value by value did not, and the bytes of a frame
/// are written several times faster.
pub fn put<const N: usize>(out: &mut Vec<u8>, floats: [f32; N]) {
    let start = out.len();
    out.resize(start + 4 * N, 0);
    for (slot, value) in out[start..].as_chunks_mut::<4>().0.iter_mut().zip(floats) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floats_follow_what_is_already_there_in_little_endian() {
        let mut out = vec![7];
        put(&mut out, [1.0, -2.5]);
        let mut expected = vec![7];
        expected.extend_from_slice(&1.0_f32.to_le_bytes());
        expected.extend_from_slice(&(-2.5_f32).to_le_bytes());
        assert_eq!(out, expected);
    }
}
