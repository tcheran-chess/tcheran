use crate::{
    chess::{
        MoveObserver,
        moves::{Move, attacks, bishop_attacks, king_attacks, knight_attacks, pawn_attacks, rook_attacks},
        prelude::*,
        rays::ray_skewering,
    },
    engine::eval::nnue::{Accumulator, features::threats::index::threat_feature_index, network::L1, nnue::NETWORK},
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
        self.diff(board, sq, piece, true);
    }

    fn remove(&mut self, board: &Board, sq: Square, piece: Piece) {
        self.diff(board, sq, piece, false);
    }
}

impl ThreatsStackEntry {
    pub fn refs(&self, game: &Game) -> (&Accumulator, &Accumulator) {
        (&self.accumulators[game.player], &self.accumulators[!game.player])
    }

    pub fn clear(&mut self) {
        self.changes.clear();
        self.correct = [false; Player::N];
    }

    pub(in crate::engine::eval::nnue) fn refresh(&mut self, board: &Board, pov: Player) {
        self.accumulators[pov] = Accumulator([0; L1]);

        let mut features = vec![];

        let occupied = board.occupancy();
        let king = board.king_square(pov);

        for from in board.occupancy() & !board.all_kings() {
            let piece = board.piece_guaranteed_at(from);
            let attacked = attacks(piece, from, occupied) & occupied;

            for to in attacked {
                let threatened = board.piece_guaranteed_at(to);

                if let Some(feature) = threat_feature_index((piece, from), (threatened, to), king, pov) {
                    features.push(feature);
                }
            }
        }

        for feature in features {
            let weights = &NETWORK.l0_threat_weights[feature];
            for (value, &weight) in self.accumulators[pov].0.iter_mut().zip(weights) {
                *value += i16::from(weight);
            }
        }

        self.correct[pov] = true;
    }

    fn diff(&mut self, board: &Board, sq: Square, piece: Piece, add: bool) {
        let features = &mut self.changes.features;
        let occupancy = board.occupancy();
        let feat_from = (piece, sq);

        // Outgoing threats
        let threatened = attacks(piece, sq, occupancy) & occupancy;

        for player in Player::ALL {
            let threatened = threatened & board.occupancy_for(player);

            for to in threatened {
                let threatened_piece = board.piece_guaranteed_at(to);
                features.push((feat_from, (threatened_piece, to), add));
            }
        }

        // Incoming slider threats
        let bishop_attacks = bishop_attacks(sq, occupancy);
        let rook_attacks = rook_attacks(sq, occupancy);
        let slider_attacks = bishop_attacks | rook_attacks;

        let slider_threats = ((board.all_diagonal_sliders() & bishop_attacks)
            | (board.all_orthogonal_sliders() & rook_attacks))
            & occupancy;

        for slider_threat_sq in slider_threats {
            let slider_threat_piece = board.piece_guaranteed_at(slider_threat_sq);

            features.push(((slider_threat_piece, slider_threat_sq), feat_from, add));

            let on_revealed_ray =
                ray_skewering(slider_threat_sq, sq).without(slider_threat_sq) & occupancy & slider_attacks;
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
        let non_slider_threats = {
            let white_pawn_attacks = pawn_attacks(sq, White) & board.pawns(Black);
            let black_pawn_attacks = pawn_attacks(sq, Black) & board.pawns(White);
            let knight_attacks = knight_attacks(sq) & board.all_knights();
            let king_attacks = king_attacks(sq) & board.all_kings();

            (white_pawn_attacks | black_pawn_attacks | knight_attacks | king_attacks) & occupancy
        };

        for non_slider_threat_sq in non_slider_threats {
            let non_slider_threat_piece = board.piece_guaranteed_at(non_slider_threat_sq);
            features.push(((non_slider_threat_piece, non_slider_threat_sq), feat_from, add));
        }
    }

    pub fn update(&mut self, prev: &Self, king: Square, pov: Player) {
        let acc = &mut self.accumulators[pov];
        let mut initialized = false;

        for &(from, to, added) in &self.changes.features {
            let Some(idx) = threat_feature_index(from, to, king, pov) else {
                continue;
            };

            let weights = &NETWORK.l0_threat_weights[idx];
            let sign = if added { 1 } else { -1 };

            for ((value, &previous), &weight) in acc.0.iter_mut().zip(&prev.accumulators[pov].0).zip(weights) {
                let base = if initialized { *value } else { previous };
                *value = base + i16::from(weight) * sign;
            }

            initialized = true;
        }

        if !initialized {
            acc.0.copy_from_slice(&prev.accumulators[pov].0);
        }

        self.correct[pov] = true;
    }
}
