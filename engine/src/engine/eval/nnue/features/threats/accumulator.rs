use crate::{
    chess::{
        MoveObserver,
        moves::{Move, attacks, bishop_attacks, knight_attacks, pawn_attacks, rook_attacks},
        prelude::*,
        rays::ray_skewering,
    },
    engine::eval::nnue::{
        Accumulator, features::threats::index::threat_feature_index, network::L1, nnue::NETWORK, simd,
    },
    util::arrayvec::ArrayVec,
};

const MAX_THREAT_CHANGES: usize = 80;

#[derive(Debug, Clone)]
pub struct ThreatChanges {
    pub features: ArrayVec<((Piece, Square), (Piece, Square), bool), MAX_THREAT_CHANGES>,
    pub mv: Move,
    pub moved_piece: Piece,
}

impl ThreatChanges {
    pub fn uninit() -> Self {
        Self {
            features: ArrayVec::new(),

            // Values chosen arbitrarily since they will always be overwritten
            mv: Move::quiet(H8, H8),
            moved_piece: Piece::WHITE_PAWN,
        }
    }

    pub fn clear(&mut self) {
        self.features.clear();

        self.mv = Move::quiet(H8, H8);
        self.moved_piece = Piece::WHITE_PAWN;
    }
}

#[derive(Clone)]
pub struct ThreatsStackEntry {
    pub(super) accumulators: [Accumulator; Player::N],
    pub(super) changes: ThreatChanges,
    pub(super) correct: [bool; Player::N],
}

impl Default for ThreatsStackEntry {
    fn default() -> Self {
        Self {
            accumulators: [Accumulator([0; L1]), Accumulator([0; L1])],
            changes: ThreatChanges::uninit(),
            correct: [false; Player::N],
        }
    }
}

impl MoveObserver for ThreatsStackEntry {
    fn init(&mut self, moved_piece: Piece, mv: Move) {
        self.changes.moved_piece = moved_piece;
        self.changes.mv = mv;
    }

    fn set(&mut self, board: &Board, sq: Square, piece: Piece) {
        self.single_change_threats(board, sq, piece, true);
    }

    fn remove(&mut self, board: &Board, sq: Square, piece: Piece) {
        self.single_change_threats(board, sq, piece, false);
    }

    fn change(&mut self, board: &Board, sq: Square, old: Piece, new: Piece) {
        self.piece_change_threats(board, sq, old, new);
    }
}

const REGISTERS: usize = cfg_select! {
    target_feature = "avx512f" => L1 / simd::I16_LANES,
    _ => 8,
};

impl ThreatsStackEntry {
    pub fn refs(&self, game: &Game) -> (&Accumulator, &Accumulator) {
        (&self.accumulators[game.player], &self.accumulators[!game.player])
    }

    pub fn clear(&mut self) {
        self.changes.clear();
        self.correct = [false; Player::N];
    }

    pub(in crate::engine::eval::nnue) fn refresh(&mut self, board: &Board, pov: Player) {
        let mut features = ArrayVec::<usize, 255>::new();

        let occupied = board.occupancy();
        let king = board.king_square(pov);

        for from in board.occupancy() & !board.all_kings() {
            let piece = board.piece_guaranteed_at(from);
            let attacked = attacks(piece, from, occupied) & occupied & !board.all_kings();

            for to in attacked {
                let threatened = board.piece_guaranteed_at(to);
                let feature = threat_feature_index((piece, from), (threatened, to), king, pov);

                if feature < 0 {
                    continue;
                }

                features.push(feature as usize);
            }
        }

        unsafe {
            use simd::*;

            for l1 in (0..L1).step_by(REGISTERS * I16_LANES) {
                let mut registers = [zero_i16s(); REGISTERS];

                let output = self.accumulators[pov].0.as_mut_ptr();

                let mut add_idx = 0;

                while add_idx < features.len() {
                    let add_values = NETWORK.l0_threat_weights[features[add_idx]].as_ptr().add(l1);

                    for (i, register) in registers.iter_mut().enumerate() {
                        let add_weights = load_i8s_as_i16s(add_values.add(i * I16_LANES).cast());
                        *register = add_i16s(*register, add_weights);
                    }

                    add_idx += 1;
                }

                for (i, register) in registers.iter().enumerate() {
                    store_i16s(output.add(l1 + i * I16_LANES), *register);
                }
            }
        }

        self.correct[pov] = true;
    }

    #[inline(always)]
    fn push_outgoing_threats(
        &mut self,
        board: &Board,
        sq: Square,
        piece: Piece,
        add: bool,
        bishop_attacks: Bitboard,
        rook_attacks: Bitboard,
    ) {
        let threatened = match piece.kind {
            Pawn => pawn_attacks(sq, piece.player) & !board.all_diagonal_sliders(),
            Knight => knight_attacks(sq),
            Bishop => bishop_attacks & !board.all_queens(),
            Rook => rook_attacks & !board.all_queens(),
            Queen => bishop_attacks | rook_attacks,
            King => Bitboard::EMPTY,
        } & board.occupancy()
            & !board.all_kings();

        for to in threatened {
            let threatened_piece = board.piece_guaranteed_at(to);
            self.changes.features.push(((piece, sq), (threatened_piece, to), add));
        }
    }

    fn single_change_threats(&mut self, board: &Board, sq: Square, piece: Piece, add: bool) {
        let occupancy = board.occupancy();
        let bishop_attacks = bishop_attacks(sq, occupancy);
        let rook_attacks = rook_attacks(sq, occupancy);
        self.push_outgoing_threats(board, sq, piece, add, bishop_attacks, rook_attacks);

        let features = &mut self.changes.features;
        let feat_from = (piece, sq);
        let slider_attacks = bishop_attacks | rook_attacks;
        let targets = occupancy & !board.all_kings();

        // Incoming slider threats
        let slider_threats =
            (board.all_diagonal_sliders() & bishop_attacks) | (board.all_orthogonal_sliders() & rook_attacks);

        for slider_threat_sq in slider_threats {
            let slider_threat_piece = board.piece_guaranteed_at(slider_threat_sq);

            if piece.kind != King && (piece.kind != Queen || slider_threat_piece.kind == Queen) {
                features.push(((slider_threat_piece, slider_threat_sq), feat_from, add));
            }

            let on_revealed_ray =
                ray_skewering(slider_threat_sq, sq).without(slider_threat_sq) & targets & slider_attacks;
            let revealed_threat_sq = on_revealed_ray.into_iter().next();

            if let Some(revealed_threat_sq) = revealed_threat_sq {
                let revealed_threat_piece = board.piece_guaranteed_at(revealed_threat_sq);
                features.push((
                    (slider_threat_piece, slider_threat_sq),
                    (revealed_threat_piece, revealed_threat_sq),
                    !add,
                ));
            }
        }

        // Incoming non-slider threats
        if piece.kind == King {
            return;
        }

        let knight_attacks = knight_attacks(sq) & board.all_knights();
        let non_slider_threats = if matches!(piece.kind, Bishop | Queen) {
            knight_attacks
        } else {
            let white_pawn_attacks = pawn_attacks(sq, White) & board.pawns(Black);
            let black_pawn_attacks = pawn_attacks(sq, Black) & board.pawns(White);

            white_pawn_attacks | black_pawn_attacks | knight_attacks
        };

        for non_slider_threat_sq in non_slider_threats {
            let non_slider_threat_piece = board.piece_guaranteed_at(non_slider_threat_sq);
            features.push(((non_slider_threat_piece, non_slider_threat_sq), feat_from, add));
        }
    }

    fn piece_change_threats(&mut self, board: &Board, sq: Square, old_piece: Piece, new_piece: Piece) {
        let occupancy = board.occupancy();
        let bishop_attacks = bishop_attacks(sq, occupancy);
        let rook_attacks = rook_attacks(sq, occupancy);

        self.push_outgoing_threats(board, sq, old_piece, false, bishop_attacks, rook_attacks);
        self.push_outgoing_threats(board, sq, new_piece, true, bishop_attacks, rook_attacks);

        let sliders = (bishop_attacks & board.all_diagonal_sliders()) | (rook_attacks & board.all_orthogonal_sliders());
        let knights = knight_attacks(sq) & board.all_knights();
        let pawns = (pawn_attacks(sq, White) & board.pawns(Black)) | (pawn_attacks(sq, Black) & board.pawns(White));

        let incoming = |piece: Piece| match piece.kind {
            King => Bitboard::EMPTY,
            Queen => knights | (sliders & board.all_queens()),
            Bishop => knights | sliders,
            _ => knights | sliders | pawns,
        };

        let old_incoming_threats = incoming(old_piece);
        let new_incoming_threats = incoming(new_piece);

        for from in old_incoming_threats | new_incoming_threats {
            let attacking_piece = board.piece_guaranteed_at(from);

            if old_incoming_threats.contains(from) {
                self.changes
                    .features
                    .push(((attacking_piece, from), (old_piece, sq), false));
            }

            if new_incoming_threats.contains(from) {
                self.changes
                    .features
                    .push(((attacking_piece, from), (new_piece, sq), true));
            }
        }
    }

    pub fn update(&mut self, prev: &Self, king: Square, pov: Player) {
        unsafe {
            use simd::*;

            let mut adds = ArrayVec::<usize, 256>::new();
            let mut subs = ArrayVec::<usize, 256>::new();

            for &(from, to, added) in &self.changes.features {
                let idx = threat_feature_index(from, to, king, pov);
                if idx < 0 {
                    continue;
                }

                (if added { &mut adds } else { &mut subs }).push(idx as usize);
            }

            let mut registers = [zero_i16s(); REGISTERS];

            for l1 in (0..L1).step_by(REGISTERS * I16_LANES) {
                let input = prev.accumulators[pov].0.as_ptr();
                let output = self.accumulators[pov].0.as_mut_ptr();

                for (i, register) in registers.iter_mut().enumerate() {
                    *register = load_i16s(input.add(l1 + i * I16_LANES));
                }

                let mut add_idx = 0;
                let mut sub_idx = 0;

                while add_idx < adds.len() && sub_idx < subs.len() {
                    let add_values = NETWORK.l0_threat_weights[adds[add_idx]].as_ptr().add(l1);
                    let sub_values = NETWORK.l0_threat_weights[subs[sub_idx]].as_ptr().add(l1);

                    for (i, register) in registers.iter_mut().enumerate() {
                        let add_weights = load_i8s_as_i16s(add_values.add(i * I16_LANES).cast());
                        let sub_weights = load_i8s_as_i16s(sub_values.add(i * I16_LANES).cast());
                        *register = add_i16s(*register, sub_i16s(add_weights, sub_weights));
                    }

                    add_idx += 1;
                    sub_idx += 1;
                }

                while add_idx < adds.len() {
                    let add_values = NETWORK.l0_threat_weights[adds[add_idx]].as_ptr().add(l1);

                    for (i, register) in registers.iter_mut().enumerate() {
                        let add_weights = load_i8s_as_i16s(add_values.add(i * I16_LANES).cast());
                        *register = add_i16s(*register, add_weights);
                    }

                    add_idx += 1;
                }

                while sub_idx < subs.len() {
                    let sub_values = NETWORK.l0_threat_weights[subs[sub_idx]].as_ptr().add(l1);

                    for (i, register) in registers.iter_mut().enumerate() {
                        let sub_weights = load_i8s_as_i16s(sub_values.add(i * I16_LANES).cast());
                        *register = sub_i16s(*register, sub_weights);
                    }

                    sub_idx += 1;
                }

                for (i, register) in registers.iter().enumerate() {
                    store_i16s(output.add(l1 + i * I16_LANES), *register);
                }
            }
        }

        self.correct[pov] = true;
    }
}
