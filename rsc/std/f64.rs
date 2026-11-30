//! `std::f64` (P's port): six of core's `f64::consts`, in core 1.97's literal
//! text (so the bits are core's). Each const is eager at import until C's
//! lazy consts, so the other 15 stable ones wait (README). The primitive's
//! own items (`f64::MAX`, `f64::NAN`, ..) are rsc's, not this module's.

pub mod consts {
    /// Archimedes' constant (π)
    pub const PI: f64 = 3.14159265358979323846264338327950288_f64;
    /// The full circle constant (τ)
    pub const TAU: f64 = 6.28318530717958647692528676655900577_f64;
    /// sqrt(2)
    pub const SQRT_2: f64 = 1.41421356237309504880168872420969808_f64;
    /// Euler's number (e)
    pub const E: f64 = 2.71828182845904523536028747135266250_f64;
    /// ln(2)
    pub const LN_2: f64 = 0.693147180559945309417232121458176568_f64;
    /// ln(10)
    pub const LN_10: f64 = 2.30258509299404568401799145468436421_f64;
}
