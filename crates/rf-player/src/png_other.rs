//! Outside Windows there is no WIC to decode QuickTime's PNG codec, so nothing is registered and
//! such a track does not open (the rest of the player is unaffected).

pub(crate) fn register() {}
