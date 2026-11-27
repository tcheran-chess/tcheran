mod cache;
pub mod features;
pub mod inference;
pub mod network;
mod nnue;
#[cfg(any(target_feature = "avx512bw", target_feature = "avx2", target_feature = "neon"))]
mod simd;

pub(super) use nnue::Accumulator;
pub use nnue::NNUE;

pub fn init() {
    features::init();
}
