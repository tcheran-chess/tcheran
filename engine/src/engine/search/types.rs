use std::{
    cmp::{Ordering, Reverse},
    sync::{OnceLock, atomic::AtomicU64},
    time::{Duration, Instant},
};

use crate::{
    chess::prelude::*,
    engine::{
        eval::{Eval, nnue::NNUE},
        options::EngineOptions,
        search::{
            MAX_PLIES_ARRAY_SIZE,
            principal_variation::PrincipalVariation,
            tables::Tables,
            time_control::{StopControl, TimeStrategy},
        },
        tablebases::Tablebase,
        transposition_table::{NodeBound, TranspositionTable},
        util::buffered_atomic_counter::BufferedAtomicU64,
    },
};

pub struct PersistentState {
    pub tt: TranspositionTable,
    pub tablebase: Tablebase,

    pub node_counter: AtomicU64,
    pub tbhits_counter: AtomicU64,
}

impl PersistentState {
    pub fn new(tt_size_mb: usize) -> Self {
        Self::with_tablebase(tt_size_mb, &Tablebase::new())
    }

    pub fn with_tablebase(tt_size_mb: usize, tb: &Tablebase) -> Self {
        Self {
            tt: TranspositionTable::new(tt_size_mb),
            tablebase: tb.clone(),

            node_counter: AtomicU64::default(),
            tbhits_counter: AtomicU64::default(),
        }
    }

    pub fn new_search(&self) {
        self.tt.new_generation();
        self.reset_counters();
    }

    pub fn reset(&mut self, options: &EngineOptions) {
        self.tt.reset(options.threads);
        self.reset_counters();
    }

    fn reset_counters(&self) {
        self.node_counter.store(0, std::sync::atomic::Ordering::Relaxed);
        self.tbhits_counter.store(0, std::sync::atomic::Ordering::Relaxed);
    }
}

pub struct ThreadData {
    pub id: usize,
    pub tables: Tables,
    pub nnue: NNUE,
    pub stack: SearchStack,
}

impl ThreadData {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            tables: Tables::new(),
            nnue: NNUE::new(),
            stack: SearchStack::new(),
        }
    }

    pub fn new_search(&mut self, game: &Game) {
        self.nnue.setup(&game.board);
        self.stack = SearchStack::new();
    }

    pub fn reset(&mut self) {
        self.tables = Tables::new();
        self.nnue = NNUE::new();
        self.stack = SearchStack::new();
    }

    pub fn mut_refs(&mut self) -> (&mut Tables, &mut SearchStack, &mut NNUE) {
        (&mut self.tables, &mut self.stack, &mut self.nnue)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RootMove {
    pub mv: Move,
    pub pv: PrincipalVariation,

    pub score: Eval,
    pub bound: NodeBound,

    pub tb_score: Eval,
    pub tb_rank: i32,

    pub depth: Depth,

    pub nodes: u64,
}

impl RootMove {
    pub fn for_move(mv: Move) -> Self {
        Self {
            mv,
            pv: PrincipalVariation::new(),

            score: Eval::NONE,
            bound: NodeBound::None,

            tb_score: Eval::NONE,
            tb_rank: 0,

            depth: Depth::ZERO,

            nodes: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RootMoves(Vec<RootMove>);

impl RootMoves {
    pub fn new(moves: Vec<RootMove>) -> Self {
        Self(moves)
    }

    pub fn default_for(game: &Game) -> Self {
        let moves = game.moves().iter().map(|mv| RootMove::for_move(*mv)).collect();

        Self::new(moves)
    }

    pub fn get_mut(&mut self, mv: Move) -> &mut RootMove {
        self.find_mut(mv)
            .unwrap_or_else(|| panic!("No matching root move: {mv:?}"))
    }

    fn find(&self, mv: Move) -> Option<&RootMove> {
        self.0.iter().find(|m| m.mv == mv)
    }

    fn find_mut(&mut self, mv: Move) -> Option<&mut RootMove> {
        self.0.iter_mut().find(|m| m.mv == mv)
    }

    pub fn has_move(&self, mv: Move) -> bool {
        self.find(mv).is_some()
    }

    pub fn retain(&mut self, f: impl FnMut(&RootMove) -> bool) {
        self.0.retain(f);
    }

    pub fn sort(&mut self) {
        self.0
            .sort_by_key(|root_move| Reverse(root_move.pv.first().map_or(Eval::NONE, |_| root_move.score)));
    }

    pub fn best(&self) -> RootMove {
        self.0[0]
    }
}

#[derive(Debug, Clone)]
pub struct RootTbInfo {
    pub probe_wdl: bool,
}

impl RootTbInfo {
    pub fn correct_score(&self, root_mv: &RootMove, result: &mut SearchResult) {
        if !result.score.is_win() && root_mv.tb_score.is_win() {
            result.score = Eval::tb_mate_in(0);
            result.bound = NodeBound::Exact;
        }

        if !result.score.is_loss() && root_mv.tb_score.is_loss() {
            result.score = Eval::tb_mated_in(0);
            result.bound = NodeBound::Exact;
        }
    }
}

#[repr(align(64))]
pub struct SearchContext<'s> {
    pub tt: &'s TranspositionTable,
    pub tablebase: &'s Tablebase,
    pub options: &'s EngineOptions,

    pub tables: &'s mut Tables,
    pub nnue: &'s mut NNUE,
    pub stack: &'s mut SearchStack,

    pub root_moves: RootMoves,
    pub root_tb_info: Option<RootTbInfo>,

    time_control: TimeStrategy,

    pub id: usize,
    pub max_depth_reached: u8,
    pub root_depth: Depth,
    pub was_hard_stopped: bool,
    pub nodes: BufferedAtomicU64<'s>,
    pub tbhits: BufferedAtomicU64<'s>,

    pub in_nmp: bool,
}

impl<'s> SearchContext<'s> {
    pub fn new(
        id: usize,
        game: &Game,
        tt: &'s TranspositionTable,
        tablebase: &'s Tablebase,
        node_counter: &'s AtomicU64,
        tbhits_counter: &'s AtomicU64,
        tables: &'s mut Tables,
        search_stack: &'s mut SearchStack,
        nnue: &'s mut NNUE,
        root_moves: RootMoves,
        root_tb_info: Option<RootTbInfo>,
        time_control: TimeControl,
        stop_control: StopControl,
        options: &'s EngineOptions,
    ) -> Self {
        Self {
            tt,
            tablebase,
            options,

            tables,
            stack: search_stack,
            nnue,
            time_control: TimeStrategy::new(game, time_control, stop_control, options),

            root_moves,
            root_tb_info,

            id,
            max_depth_reached: 0,
            root_depth: Depth::ZERO,
            was_hard_stopped: false,
            nodes: BufferedAtomicU64::new(node_counter),
            tbhits: BufferedAtomicU64::new(tbhits_counter),

            in_nmp: false,
        }
    }
}

impl SearchContext<'_> {
    pub fn should_start_new_search(&mut self, depth: Depth) -> bool {
        self.time_control.should_start_new_search(self.nodes.get(), depth)
    }

    pub fn stopped(&mut self) -> bool {
        self.time_control.stopped(self.nodes.get(), self.root_depth)
    }

    pub fn update_after_search(&mut self, best_move: &RootMove) {
        self.time_control.update_after_search(best_move, self.nodes.get());
    }
}

#[repr(align(64))]
pub struct SearchStack([SearchStackEntry; MAX_PLIES_ARRAY_SIZE]);

impl SearchStack {
    pub const fn new() -> Self {
        Self([const { SearchStackEntry::new() }; MAX_PLIES_ARRAY_SIZE])
    }

    pub fn get(&mut self, plies: u8) -> &mut SearchStackEntry {
        &mut self.0[plies as usize]
    }

    pub fn last(&self, plies: u8) -> Option<&SearchStackEntry> {
        self.get_prev(plies, 1)
    }

    pub fn get_prev(&self, plies: u8, i: usize) -> Option<&SearchStackEntry> {
        let plies = plies as usize;

        if i > plies {
            return None;
        }

        Some(&self.0[plies - i])
    }
}

pub struct SearchStackEntry {
    pub mv: Option<(Move, Piece)>,
    pub eval: Eval,

    pub excluded_mv: Option<Move>,
    pub double_extensions: u8,
    pub fail_highs: u8,
    pub reduction: i32,
}

impl SearchStackEntry {
    pub const fn new() -> Self {
        Self {
            mv: None,
            eval: Eval::MIN,

            excluded_mv: None,
            double_extensions: 0,
            fail_highs: 0,
            reduction: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TimeControl {
    Clocks { clocks: Clocks, start_time: Instant },
    ExactTime { time: Duration, start_time: Instant },
    Depth(Depth),
    Nodes { soft: Option<u64>, hard: Option<u64> },
    Infinite,
}

#[derive(Debug, Clone)]
pub struct Clocks {
    pub clocks: [Option<Duration>; Player::N],
    pub increments: [Option<Duration>; Player::N],
    pub moves_to_go: Option<u32>,
}

impl Clocks {
    pub fn for_player(&self, player: Player) -> (Duration, Duration) {
        (self.clocks[player].unwrap_or_default(), self.increments[player].unwrap_or_default())
    }
}

#[derive(Clone)]
pub struct SearchResult {
    pub id: usize,
    pub mv: Move,
    pub score: Eval,
    pub bound: NodeBound,
    pub depth: u8,
    pub seldepth: u8,
    pub pv: PrincipalVariation,
    pub stats: SearchStats,
}

impl SearchResult {
    pub fn from_move(mv: &RootMove, ctx: &SearchContext<'_>) -> Self {
        let mut result = Self {
            id: ctx.id,
            mv: mv.mv,
            depth: mv.depth.as_u8(),
            seldepth: ctx.max_depth_reached,
            score: mv.score,
            bound: mv.bound,
            pv: mv.pv,
            stats: SearchStats::from_ctx(ctx),
        };

        // If we're in a tablebase position and search returned a score that doesn't match
        // the tablebase score (e.g. search returns a non-win score, but we know it's a win from the
        // tablebase) then we display the tablebase score instead.
        if let Some(ref root_tb_info) = ctx.root_tb_info {
            root_tb_info.correct_score(mv, &mut result);
        }

        result
    }
}

impl std::fmt::Debug for SearchResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[mv={:?}, score={:?}, depth={}]", self.mv, self.score.0, self.depth)
    }
}

#[derive(Clone)]
pub struct SearchStats {
    pub time: Duration,
    pub nodes: u64,
    pub tbhits: u64,
    pub hashfull: u64,
}

impl SearchStats {
    pub fn from_ctx(ctx: &SearchContext<'_>) -> Self {
        Self {
            time: ctx.time_control.elapsed(),
            nodes: ctx.nodes.get_global(),
            tbhits: ctx.tbhits.get_global(),
            hashfull: ctx.tt.occupancy(),
        }
    }
}

pub trait Reporter {
    fn generic_report(&self, s: &str);
    fn error(&self, s: &str);

    fn report_search_progress(&self, game: &Game, result: &SearchResult);

    fn best_move(&self, game: &Game, mv: Move);
}

pub struct NullReporter;

impl Reporter for NullReporter {
    fn generic_report(&self, _: &str) {}
    fn error(&self, _: &str) {}

    fn report_search_progress(&self, _: &Game, _: &SearchResult) {}

    fn best_move(&self, _: &Game, _: Move) {}
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub struct ScoreWindow {
    pub alpha: Eval,
    pub beta: Eval,
}

impl ScoreWindow {
    pub fn new(alpha: Eval, beta: Eval) -> Self {
        Self { alpha, beta }
    }

    pub fn zero_window_around_alpha(&self) -> Self {
        Self {
            alpha: self.alpha,
            beta: self.alpha + 1,
        }
    }

    pub fn zero_window_around_beta(&self) -> Self {
        Self {
            alpha: self.beta - 1,
            beta: self.beta,
        }
    }

    pub fn clamp_alpha(&mut self, max: Eval) {
        self.alpha = self.alpha.max(max);
    }

    pub fn clamp_beta(&mut self, min: Eval) {
        self.beta = self.beta.min(min);
    }

    pub fn is_zero_window(&self) -> bool {
        self.alpha == self.beta - 1
    }
}

impl std::ops::Neg for ScoreWindow {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self {
            alpha: -self.beta,
            beta: -self.alpha,
        }
    }
}

impl From<Eval> for ScoreWindow {
    fn from(e: Eval) -> Self {
        Self::new(e, e)
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub struct Depth(pub u8);

impl Depth {
    pub const ZERO: Self = Self(0);

    pub const fn as_u8(self) -> u8 {
        self.0
    }

    pub const fn as_i32(self) -> i32 {
        self.0 as i32
    }

    pub const fn idx(self) -> usize {
        self.0 as usize
    }
}

impl PartialEq<u8> for Depth {
    fn eq(&self, other: &u8) -> bool {
        self.0 == *other
    }
}

impl PartialOrd<u8> for Depth {
    fn partial_cmp(&self, other: &u8) -> Option<Ordering> {
        self.0.partial_cmp(other)
    }
}

impl std::ops::Add<Self> for Depth {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl std::ops::Add<u8> for Depth {
    type Output = Self;

    fn add(self, rhs: u8) -> Self::Output {
        Self(self.0.saturating_add(rhs))
    }
}

impl std::ops::Add<i8> for Depth {
    type Output = Self;

    fn add(self, rhs: i8) -> Self::Output {
        Self(self.0.saturating_add_signed(rhs))
    }
}

impl std::ops::AddAssign<u8> for Depth {
    fn add_assign(&mut self, rhs: u8) {
        self.0 = self.0.saturating_add(rhs);
    }
}

impl std::ops::Sub<Self> for Depth {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0.saturating_sub(rhs.0))
    }
}

impl std::ops::Sub<u8> for Depth {
    type Output = Self;

    fn sub(self, rhs: u8) -> Self::Output {
        Self(self.0.saturating_sub(rhs))
    }
}

impl std::ops::SubAssign<u8> for Depth {
    fn sub_assign(&mut self, rhs: u8) {
        self.0 = self.0.saturating_sub(rhs);
    }
}

impl std::ops::Mul<i32> for Depth {
    type Output = i32;

    fn mul(self, rhs: i32) -> Self::Output {
        i32::from(self.0) * rhs
    }
}

impl std::ops::Mul<Self> for Depth {
    type Output = i32;

    fn mul(self, rhs: Self) -> Self::Output {
        i32::from(self.0) * i32::from(rhs.0)
    }
}

impl std::ops::Div<u8> for Depth {
    type Output = Self;

    fn div(self, rhs: u8) -> Self::Output {
        Self(self.0 / rhs)
    }
}

impl std::ops::Div<i32> for Depth {
    type Output = i32;

    fn div(self, rhs: i32) -> Self::Output {
        i32::from(self.0) / rhs
    }
}

impl std::fmt::Display for Depth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub struct SearchResults(Vec<OnceLock<SearchResult>>);

impl SearchResults {
    pub fn new(n: usize) -> Self {
        Self((0..n).map(|_| OnceLock::new()).collect::<Vec<OnceLock<SearchResult>>>())
    }

    pub fn set(&self, n: usize, result: &SearchResult) {
        _ = self
            .0
            .get(n)
            .expect("Should have unique access to set result for our thread")
            .set(result.clone());
    }

    pub fn get(&self) -> Vec<SearchResult> {
        self.0
            .iter()
            .map(|l| l.get().expect("Every thread should've reported a result"))
            .cloned()
            .collect::<Vec<_>>()
    }
}
