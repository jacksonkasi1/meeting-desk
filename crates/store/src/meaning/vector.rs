//! How vectors are kept: a scale, and each number in one byte. That is a
//! quarter of the space, so a search has a quarter to decrypt, and the order of
//! what it finds hardly changes.

/// Bytes of the scale before the numbers.
const SCALE: usize = 4;

/// None for a vector that says nothing.
pub(super) fn pack(vector: &[f32]) -> Option<Vec<u8>> {
    let largest = vector.iter().fold(0.0f32, |most, v| most.max(v.abs()));
    if !largest.is_normal() || vector.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let scale = largest / f32::from(i8::MAX);
    let mut out = Vec::with_capacity(SCALE + vector.len());
    out.extend(scale.to_le_bytes());
    out.extend(vector.iter().map(|v| (v / scale).round() as i8 as u8));
    Some(out)
}

/// The dot product with a whole vector. None when they do not belong together.
pub(super) fn closeness(question: &[f32], packed: &[u8]) -> Option<f32> {
    let (scale, numbers) = packed.split_first_chunk::<SCALE>()?;
    if numbers.len() != question.len() {
        return None;
    }
    // In lanes, so that the compiler can do several at once.
    const LANES: usize = 16;
    let mut sums = [0.0f32; LANES];
    let (q, q_rest) = question.as_chunks::<LANES>();
    let (n, n_rest) = numbers.as_chunks::<LANES>();
    for (q, n) in q.iter().zip(n) {
        for lane in 0..LANES {
            sums[lane] += q[lane] * f32::from(n[lane] as i8);
        }
    }
    let rest = q_rest.iter().zip(n_rest);
    let rest: f32 = rest.map(|(q, n)| q * f32::from(*n as i8)).sum();
    Some((sums.iter().sum::<f32>() + rest) * f32::from_le_bytes(*scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that look random and are the same each time.
    pub fn random(seed: u64) -> impl FnMut() -> f32 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / (1u64 << 23) as f32 - 1.0
        }
    }

    fn unit(mut vector: Vec<f32>) -> Vec<f32> {
        let length = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
        vector.iter_mut().for_each(|v| *v /= length);
        vector
    }

    #[test]
    fn a_quarter_of_the_space_hardly_changes_the_order() {
        // Around a few subjects, so that many are about as close, which is the
        // hard case.
        let mut next = random(7);
        let mut vector = || -> Vec<f32> { (0..256).map(|_| next()).collect() };
        let subjects: Vec<_> = (0..20).map(|_| vector()).collect();
        let near = |subject: &[f32], own: Vec<f32>| {
            let mixed = subject.iter().zip(own).map(|(a, b)| a + b * 0.8);
            unit(mixed.collect())
        };
        let pieces: Vec<_> = (0..3000)
            .map(|i| near(&subjects[i % 20], vector()))
            .collect();
        let packed: Vec<_> = pieces.iter().map(|p| pack(p).unwrap()).collect();
        let mut kept = 0;
        for subject in &subjects {
            let question = near(subject, vector());
            let exact = |p: &Vec<f32>| p.iter().zip(&question).map(|(a, b)| a * b).sum::<f32>();
            let whole: Vec<f32> = pieces.iter().map(exact).collect();
            let small: Vec<f32> = packed
                .iter()
                .map(|p| closeness(&question, p).unwrap())
                .collect();
            for (a, b) in whole.iter().zip(&small) {
                assert!((a - b).abs() < 0.005, "{a} {b}");
            }
            let first = |scores: &[f32]| -> Vec<usize> {
                let mut order: Vec<usize> = (0..scores.len()).collect();
                order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
                order.truncate(24);
                order
            };
            let (whole, small) = (first(&whole), first(&small));
            assert!(small[..3].contains(&whole[0]));
            kept += whole.iter().filter(|i| small.contains(i)).count();
        }
        assert!(kept * 100 >= 20 * 24 * 95, "{kept} of {}", 20 * 24);
    }

    #[test]
    fn what_cannot_be_compared_is_left_out() {
        assert!(pack(&[0.0; 8]).is_none() && pack(&[f32::NAN, 1.0]).is_none());
        let packed = pack(&[0.6, -0.8]).unwrap();
        assert!((closeness(&[0.6, -0.8], &packed).unwrap() - 1.0).abs() < 0.01);
        assert!(closeness(&[1.0], &packed).is_none() && closeness(&[1.0], b"ab").is_none());
    }
}
