//! What a player plays: 16 kHz mono sound that is read a little at a time.

/// How a stretch of sound could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    Whole,
    /// Part of it could not be read and is silence.
    Holes,
    /// The sound no longer exists.
    Gone,
}

/// Sound that is fetched as it is needed, so that a long meeting is never in
/// memory at once.
pub trait Sound: Send {
    /// Its length in samples.
    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Fills `out` with the samples from `at` on. Past the end, and where
    /// nothing can be read, it is silence.
    fn read(&mut self, at: usize, out: &mut [i16]) -> Heard;

    /// Lets go of the sound it holds, because nothing plays for now.
    fn rest(&mut self) {}

    /// False once the sound was taken away.
    fn there(&mut self) -> bool {
        true
    }
}
