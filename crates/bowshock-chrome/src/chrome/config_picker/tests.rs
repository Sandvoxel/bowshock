//! The part of the motor chooser's tests that needs no app.

use super::*;

#[test]
fn the_digest_of_the_other_picks_ignores_their_order_and_sees_their_delays() {
    assert_eq!(quick::digest([(1, "a", 1.0), (2, "b", 2.0)]), quick::digest([(2, "b", 2.0), (1, "a", 1.0)]), "the order does not matter");
    assert_ne!(quick::digest([(1, "a", 1.0)]), quick::digest([(1, "a", 2.0)]));
    assert_ne!(quick::digest([(1, "a", 1.0)]), quick::digest(std::iter::empty()));
}
