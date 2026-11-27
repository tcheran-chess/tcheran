mod eval;
pub mod nnue;
pub mod wdl;

pub use eval::{Eval, WhiteEval, eval};

pub fn init() {
    nnue::init();
}
