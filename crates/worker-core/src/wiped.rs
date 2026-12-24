//! Buffers for speech and text that leave no copy behind when they grow.

use zeroize::Zeroizing;

/// `extend_from_slice` would free the old, smaller buffer with its contents.
pub fn append(buffer: &mut Zeroizing<Vec<u8>>, data: &[u8]) {
    let needed = buffer.len() + data.len();
    if needed > buffer.capacity() {
        let mut larger = Zeroizing::new(Vec::with_capacity(needed.next_power_of_two()));
        larger.extend_from_slice(buffer);
        *buffer = larger;
    }
    buffer.extend_from_slice(data);
}
