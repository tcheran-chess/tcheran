use crate::{
    chess::{bitboards, moves::attacks, prelude::*},
    engine::eval::nnue::nnue::should_mirror,
};

// This file finds the index of a given threat in the 60144-long set of threat features.
//
// Threats are indexed as: (Attacking piece, From square, Threatened piece, To square)
//
// Not all possible threats need to be represented as they can be redundant.
// The following combinations are excluded:
//   - King x Anything
//   - Pawn x Bishop
//   - Pawn x Queen
//   - Bishop x Queen
//   - Rook x Queen

// Represents the index of the threatened piece in the attacker's list of valid targets if present. Absent if the
// piece combination is excluded.
static mut PIECE_TARGET_INDICES: [[Option<usize>; PieceKind::N]; PieceKind::N] = [[None; PieceKind::N]; PieceKind::N];

// Represents the number of valid target types.
static mut PIECE_N_TARGET_KINDS: [usize; PieceKind::N] = [0; PieceKind::N];

// Represents the total number of attacked squares by this piece across all squares on the board.
static mut PIECE_N_ATTACKS: [usize; Piece::N] = [0; Piece::N];

// Represents the total number of attacks by all pieces before this piece.
static mut PIECE_N_LOWER_ATTACKS: [usize; Piece::N] = [0; Piece::N];

// The accumulator is structured in three layers of chunks.
// 1. (Attacker, Victim, Direction) - None if forwards is redundant with backwards e.g. Knight x Knight
// 2. (Attacker, From square)
// 3. (Attacker, From square, To square)

static mut LEVEL_1_INDICES: [[[i32; 2]; Piece::N]; Piece::N] = [[[i32::MIN; 2]; Piece::N]; Piece::N];

static mut LEVEL_2_INDICES: [[u16; Square::N]; Piece::N] = [[0; Square::N]; Piece::N];
static mut LEVEL_3_INDICES: [[[u8; Square::N]; Square::N]; Piece::N] = [[[0; Square::N]; Square::N]; Piece::N];

pub fn init() {
    init_piece_target_indices();
    init_piece_valid_targets();
    init_piece_attack_counts();
    init_attacker_victim_direction();
    init_victim();
}

#[allow(clippy::match_same_arms, reason = "For clarity")]
fn init_piece_target_indices() {
    for kind in PieceKind::ALL {
        let targets = match kind {
            Pawn => vec![Pawn, Knight, Rook],
            Knight => vec![Pawn, Knight, Bishop, Rook, Queen],
            Bishop => vec![Pawn, Knight, Bishop, Rook],
            Rook => vec![Pawn, Knight, Bishop, Rook],
            Queen => vec![Pawn, Knight, Bishop, Rook, Queen],
            King => vec![],
        };

        for (i, target) in targets.into_iter().enumerate() {
            unsafe {
                PIECE_TARGET_INDICES[kind][target] = Some(i);
            }
        }
    }
}

fn init_piece_valid_targets() {
    for kind in PieceKind::ALL {
        unsafe {
            let valid_targets = PIECE_TARGET_INDICES[kind].iter().filter(|t| t.is_some()).count();
            PIECE_N_TARGET_KINDS[kind] = valid_targets;
        }
    }
}

fn init_piece_attack_counts() {
    let mut total_attacks = 0;

    for piece in Piece::ALL {
        let mut piece_attacks: usize = 0;

        for s in Square::ALL {
            unsafe { LEVEL_2_INDICES[piece][s] = piece_attacks as u16 };

            // Pawns can't ever be on either back rank
            if piece.kind == Pawn && (s.bb() & bitboards::BACK_RANKS).any() {
                continue;
            }

            piece_attacks += attacks(piece, s, Bitboard::EMPTY).count() as usize;
        }

        unsafe {
            PIECE_N_ATTACKS[piece] = piece_attacks;
            PIECE_N_LOWER_ATTACKS[piece] = total_attacks;
            total_attacks += PIECE_N_TARGET_KINDS[piece.kind] * Player::N * piece_attacks;
        }
    }
}

fn init_attacker_victim_direction() {
    for attacker in Piece::ALL {
        let attacker_total = unsafe { PIECE_N_ATTACKS[attacker] };
        let cumulative_attacks = unsafe { PIECE_N_LOWER_ATTACKS[attacker] };

        for threatened in Piece::ALL {
            let Some(piece_target_idx) = (unsafe { PIECE_TARGET_INDICES[attacker.kind][threatened.kind] }) else {
                continue;
            };

            let player_base = unsafe { PIECE_N_TARGET_KINDS[attacker.kind] * threatened.player.idx() };
            let feature_idx = (cumulative_attacks + (player_base + piece_target_idx) * attacker_total) as isize;

            unsafe {
                LEVEL_1_INDICES[attacker][threatened][0] = feature_idx as i32;

                let excluded = attacker.kind == threatened.kind && attacker.kind != Pawn;
                if !excluded {
                    LEVEL_1_INDICES[attacker][threatened][1] = feature_idx as i32;
                }
            }
        }
    }
}

fn init_victim() {
    for piece in Piece::ALL {
        for from in Square::ALL {
            let attacks = attacks(piece, from, Bitboard::EMPTY);

            for to in Square::ALL {
                unsafe { LEVEL_3_INDICES[piece][from][to] = (attacks & Bitboard::below(to)).count() };
            }
        }
    }
}

fn relative_piece(piece: Piece, pov: Player) -> Piece {
    match pov {
        White => piece,
        Black => Piece::new(!piece.player, piece.kind),
    }
}

pub fn threat_feature_index(
    (attacker, from): (Piece, Square),
    (threatened, to): (Piece, Square),
    king: Square,
    pov: Player,
) -> isize {
    let attacker = relative_piece(attacker, pov);
    let threatened = relative_piece(threatened, pov);
    let should_mirror = should_mirror(king);
    let from = from.relative_for(pov).mirrored_horizontally_if(should_mirror);
    let to = to.relative_for(pov).mirrored_horizontally_if(should_mirror);

    let is_forwards = from.idx() < to.idx();

    let attacker_victim_direction_block = unsafe { LEVEL_1_INDICES[attacker][threatened][usize::from(is_forwards)] };
    let attacker_from_block = unsafe { LEVEL_2_INDICES[attacker][from] };
    let attacker_from_to_block = unsafe { LEVEL_3_INDICES[attacker][from][to] };

    attacker_victim_direction_block as isize + attacker_from_block as isize + attacker_from_to_block as isize
}
