use super::constants;
use crate::{
    chess::{bitboards, moves::attacks, prelude::*},
    engine::util::chars::StrParsingExtensions,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SanMove {
    Normal {
        piece: PieceKind,
        ambiguity_resolution: AmbiguityResolution,
        capture: bool,
        to: Square,
        promotion: Option<PromotionPieceKind>,
    },
    Castle(CastleSide),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbiguityResolution {
    None,
    File(File),
    Rank(Rank),
    Exact(File, Rank),
}

impl AmbiguityResolution {
    fn satisfied_by(self, sq: Square) -> bool {
        match self {
            Self::None => true,
            Self::File(file) => sq.file() == file,
            Self::Rank(rank) => sq.rank() == rank,
            Self::Exact(file, rank) => sq.file() == file && sq.rank() == rank,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    InvalidSquare,
    InvalidFile,
    InvalidRank,
    InvalidPromotionPiece,
    InvalidAmbiguityResolution,
    InvalidMove,
    AmbiguousMove,
}

fn parse_ambiguity_resolution(source: &str) -> Result<AmbiguityResolution, ParseError> {
    match source.as_bytes() {
        [] => Ok(AmbiguityResolution::None),
        &[c] => {
            let c = char::from(c);

            if let Ok(file) = parse_file(c) {
                return Ok(AmbiguityResolution::File(file));
            }

            if let Ok(rank) = parse_rank(c) {
                return Ok(AmbiguityResolution::Rank(rank));
            }

            Err(ParseError::InvalidAmbiguityResolution)
        }
        &[file, rank] => Ok(AmbiguityResolution::Exact(parse_file(char::from(file))?, parse_rank(char::from(rank))?)),
        _ => Err(ParseError::InvalidAmbiguityResolution),
    }
}

fn parse_file(c: char) -> Result<File, ParseError> {
    Ok(match c {
        'a' => File::A,
        'b' => File::B,
        'c' => File::C,
        'd' => File::D,
        'e' => File::E,
        'f' => File::F,
        'g' => File::G,
        'h' => File::H,
        _ => return Err(ParseError::InvalidFile),
    })
}

fn parse_rank(c: char) -> Result<Rank, ParseError> {
    Ok(match c {
        '1' => Rank::R1,
        '2' => Rank::R2,
        '3' => Rank::R3,
        '4' => Rank::R4,
        '5' => Rank::R5,
        '6' => Rank::R6,
        '7' => Rank::R7,
        '8' => Rank::R8,
        _ => return Err(ParseError::InvalidRank),
    })
}

fn parse_promotion_piece(piece: char) -> Result<PromotionPieceKind, ParseError> {
    Ok(match piece {
        'Q' => PromotionPieceKind::Queen,
        'R' => PromotionPieceKind::Rook,
        'N' => PromotionPieceKind::Knight,
        'B' => PromotionPieceKind::Bishop,
        _ => return Err(ParseError::InvalidPromotionPiece),
    })
}

fn parse_piece(c: char) -> Option<PieceKind> {
    match c {
        'K' => Some(King),
        'Q' => Some(Queen),
        'R' => Some(Rook),
        'B' => Some(Bishop),
        'N' => Some(Knight),
        'P' => Some(Pawn),
        _ => None,
    }
}

fn parse_from_square(from: &str) -> Result<(PieceKind, AmbiguityResolution), ParseError> {
    let mut chars = from.chars();

    if let Some(moved_piece) = chars.next().and_then(parse_piece) {
        let ambiguity_resolution = parse_ambiguity_resolution(chars.as_str())?;
        return Ok((moved_piece, ambiguity_resolution));
    }

    let ambiguity_resolution = parse_ambiguity_resolution(from)?;
    Ok((Pawn, ambiguity_resolution))
}

fn parse_to_square(sq: &str) -> Result<Square, ParseError> {
    let Some([file, rank]) = sq.as_char_array() else {
        return Err(ParseError::InvalidSquare);
    };

    let file = parse_file(file)?;
    let rank = parse_rank(rank)?;

    Ok(Square::from_file_and_rank(file, rank))
}

pub fn parse_san(san: &str) -> Result<SanMove, ParseError> {
    let san = san.trim_end_matches([constants::CHECK, constants::CHECKMATE]);
    match san {
        constants::KINGSIDE_CASTLE => return Ok(SanMove::Castle(Kingside)),
        constants::QUEENSIDE_CASTLE => return Ok(SanMove::Castle(Queenside)),
        _ => {}
    }

    let (body, promotion) = if let Some((rest, suffix)) = san.split_once(constants::PROMOTION) {
        let Some([promotion_piece]) = suffix.as_char_array() else {
            return Err(ParseError::InvalidPromotionPiece);
        };

        (rest, Some(parse_promotion_piece(promotion_piece)?))
    } else {
        (san, None)
    };

    if body.len() < 2 || !body.is_ascii() {
        return Err(ParseError::InvalidSquare);
    }

    let (from, to) = body.split_at(body.len() - 2);

    let (from, capture) = match from.strip_suffix(constants::CAPTURE) {
        Some(rest) => (rest, true),
        None => (from, false),
    };

    let (piece, ambiguity_resolution) = parse_from_square(from)?;
    let to = parse_to_square(to)?;

    Ok(SanMove::Normal {
        piece,
        ambiguity_resolution,
        capture,
        to,
        promotion,
    })
}

fn resolve_castle(game: &Game, side: CastleSide) -> Result<Move, ParseError> {
    let rook = game.castle_rights[game.player][side].ok_or(ParseError::InvalidMove)?;
    let mv = Move::castles(game.board.king_square(game.player), rook, side);
    if game.board.rooks(game.player).contains(rook) && game.is_legal(mv) {
        Ok(mv)
    } else {
        Err(ParseError::InvalidMove)
    }
}

pub fn resolve_move(game: &Game, san: SanMove) -> Result<Move, ParseError> {
    let (piece, ambiguity_resolution, capture, to, promotion) = match san {
        SanMove::Castle(side) => return resolve_castle(game, side),
        SanMove::Normal {
            piece,
            ambiguity_resolution,
            capture,
            to,
            promotion,
        } => (piece, ambiguity_resolution, capture, to, promotion),
    };

    if promotion.is_some() && piece != Pawn {
        return Err(ParseError::InvalidPromotionPiece);
    }

    let us = game.player;
    let occupied = game.board.occupancy();
    let sources = if piece == Pawn && !capture {
        let single = to.bb().backward(us);
        let double = (single & !occupied).backward(us) & bitboards::pawn_back_rank(us);
        single | double
    } else {
        attacks(Piece::new(!us, piece), to, occupied)
    };

    let mut found = None;
    for from in sources & game.board.pieces_of_kind(piece, us) {
        if !ambiguity_resolution.satisfied_by(from) {
            continue;
        }

        let mv = match (capture, promotion) {
            (true, Some(p)) => Move::capture_promotion(from, to, p),
            (false, Some(p)) => Move::push_promotion(from, to, p),
            (true, None) if piece == Pawn && game.en_passant_target == Some(to) => Move::en_passant(from, to),
            (true, None) => Move::capture(from, to),
            (false, None) if piece == Pawn && from.rank().idx().abs_diff(to.rank().idx()) == 2 => {
                Move::double_push(from, to)
            }
            (false, None) => Move::quiet(from, to),
        };

        if game.is_legal(mv) {
            if found.is_some() {
                return Err(ParseError::AmbiguousMove);
            }
            found = Some(mv);
        }
    }

    found.ok_or(ParseError::InvalidMove)
}

pub fn parse_move(game: &Game, san: &str) -> Result<Move, ParseError> {
    resolve_move(game, parse_san(san)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chess::{moves::MoveListExt, notations::fen};

    fn test_parse_san(fen: &'static str, expected_mv: (Square, Square), san: &'static str) {
        let game = Game::from_valid_fen(fen);
        let mv = parse_move(&game, san).unwrap();

        let expected_mv = game.moves().expect_matching(expected_mv.0, expected_mv.1);

        assert_eq!(mv, expected_mv);
    }

    fn test_parse_san_with_promotion(
        fen: &'static str,
        expected_mv: (Square, Square, PromotionPieceKind),
        san: &'static str,
    ) {
        let game = Game::from_valid_fen(fen);
        let mv = parse_move(&game, san).unwrap();

        let expected_mv =
            game.moves()
                .expect_matching_with_promotion(expected_mv.0, expected_mv.1, Some(expected_mv.2));

        assert_eq!(mv, expected_mv);
    }

    #[test]
    fn san_simple_pawn_move() {
        test_parse_san(fen::START_POS, (E2, E4), "e4");
    }

    #[test]
    fn san_simple_pawn_capture() {
        test_parse_san("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2", (E4, D5), "exd5");
    }

    #[test]
    fn san_simple_knight_move() {
        test_parse_san(fen::START_POS, (B1, C3), "Nc3");
    }

    #[test]
    fn san_test_en_passant() {
        test_parse_san("rnbqkbnr/ppp2ppp/4p3/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3", (E5, D6), "exd6");
    }

    #[test]
    fn san_promotion() {
        let promotion_fen = "k7/7P/8/8/8/8/8/7K w - - 0 1";

        test_parse_san_with_promotion(promotion_fen, (H7, H8, PromotionPieceKind::Knight), "h8=N");
        test_parse_san_with_promotion(promotion_fen, (H7, H8, PromotionPieceKind::Bishop), "h8=B");
        test_parse_san_with_promotion(promotion_fen, (H7, H8, PromotionPieceKind::Rook), "h8=R+");
        test_parse_san_with_promotion(promotion_fen, (H7, H8, PromotionPieceKind::Queen), "h8=Q+");
    }

    #[test]
    fn san_file_ambiguity() {
        test_parse_san("R6R/8/8/8/8/8/8/1k4K1 w - - 0 1", (A8, B8), "Rab8+");
    }

    #[test]
    fn san_rank_ambiguity() {
        test_parse_san("R7/8/8/8/8/1k4K1/8/R7 w - - 0 1", (A1, A3), "R1a3+");
    }

    #[test]
    fn san_exact_ambiguity() {
        test_parse_san("1k1K4/8/8/8/4Q2Q/8/8/7Q w - - 0 1", (H4, E1), "Qh4e1");
    }

    #[test]
    fn san_castling() {
        let fen = "1k6/8/8/8/8/8/8/R3K2R w KQ - 0 1";

        test_parse_san(fen, (E1, H1), "O-O");
        test_parse_san(fen, (E1, A1), "O-O-O");
        test_parse_san("3k4/8/8/8/8/8/8/R3K3 w Q - 0 1", (E1, A1), "O-O-O+");
    }

    #[test]
    fn san_plus_for_check() {
        test_parse_san_with_promotion("k7/6P1/8/8/8/8/8/K7 w - - 0 1", (G7, G8, PromotionPieceKind::Queen), "g8=Q+");
    }

    #[test]
    fn pawn_capture_bug_from_pgn_conversion_20260115() {
        // cxd4 was interpreted as potentially referring to a knight capture due to not filtering to pawn moves
        test_parse_san("r2qk2r/pp2b3/2n1bppn/2p1p2p/P1PP3P/1P1P1NP1/1B3PB1/RN1Q1RK1 b kq - 0 13", (C5, D4), "cxd4");
    }

    #[test]
    fn promotion_duplicate_square_ambiguity_20260115() {
        // When trying to parse out the source square, we considered the fact we saw the same square four
        // times as ambiguous when we should have deduplicated (since we have four possible promotion moves
        // from the same square)
        test_parse_san_with_promotion(
            "8/5p2/8/3k4/K3p1p1/3r4/p7/1R6 b - - 0 69",
            (A2, B1, PromotionPieceKind::Rook),
            "axb1=R",
        );
    }
}
