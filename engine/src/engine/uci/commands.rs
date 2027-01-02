use crate::engine::{search::TimeControl, uci::UciMove};

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Position {
    Fen(String),
    StartPos,
}

#[derive(Debug, Clone)]
pub enum GoMoveRestrictionType {
    Search,
    Exclude,
}

#[derive(Debug, Clone)]
pub struct GoMoveRestriction {
    pub moves: Vec<UciMove>,
    pub restriction: GoMoveRestrictionType,
}

#[derive(Debug, Clone)]
pub enum UciCommand {
    // Canon UCI commands
    Uci,
    Debug(bool),
    IsReady,
    SetOption {
        name: String,
        value: String,
    },
    UciNewGame,
    Position {
        position: Position,
        moves: Vec<UciMove>,
    },
    Go {
        time_control: TimeControl,
        move_restriction: Option<GoMoveRestriction>,
    },
    Stop,

    // OpenBench UCI commands
    Bench,
    BenchNodes,
    Speedtest {
        threads: Option<u64>,
        hash: Option<u64>,
        duration: Option<u64>,
    },
    GenFens {
        n: u64,
        seed: u64,
        book: String,
        dfrc: bool,
    },

    // Extra debug UCI commands
    PrintPosition,
    Perft {
        depth: u8,
    },
    PerftDiv {
        depth: u8,
    },
    Move {
        moves: Vec<String>,
    },
    Eval,

    Spsa,

    #[cfg(feature = "nnue-stats")]
    NnueStats,
    #[cfg(feature = "nnue-stats")]
    NnueScaling {
        path: String,
    },

    Noop,
    Quit,
}
