//! Alone in its program, because only the first use of SQLCipher counts.

mod common;

use common::Fixture;
use std::sync::Barrier;

/// SQLCipher prepares itself when it is first used, and refuses every key on
/// other threads until that is done.
#[test]
fn many_stores_can_be_the_first_at_once() {
    const STORES: usize = 16;
    let start = Barrier::new(STORES);
    std::thread::scope(|threads| {
        for _ in 0..STORES {
            threads.spawn(|| {
                start.wait();
                Fixture::new();
            });
        }
    });
}
