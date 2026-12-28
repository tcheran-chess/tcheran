use std::num::NonZeroU16;

use crate::{chess::prelude::*, util::arrayvec::ArrayVec};

pub const MAX_LEGAL_MOVES: usize = 218;

pub type MoveList = ArrayVec<Move, MAX_LEGAL_MOVES>;

pub trait MoveListExt {
    fn find_matching(&self, from: Square, to: Square, promotion: Option<PromotionPieceKind>) -> Option<Move>;

    fn contains(&self, mv: Move) -> bool;

    fn expect_matching(&self, from: Square, to: Square) -> Move;

    fn expect_matching_with_promotion(&self, from: Square, to: Square, promotion: Option<PromotionPieceKind>) -> Move;
}

impl MoveListExt for ArrayVec<Move, MAX_LEGAL_MOVES> {
    fn find_matching(&self, from: Square, to: Square, promotion: Option<PromotionPieceKind>) -> Option<Move> {
        for i in 0..self.len() {
            let mv = *self.get(i);

            if mv.from() == from && mv.to() == to && mv.promotion() == promotion {
                return Some(mv);
            }
        }

        None
    }

    fn contains(&self, mv: Move) -> bool {
        self.find_matching(mv.from(), mv.to(), mv.promotion()).is_some()
    }

    fn expect_matching(&self, from: Square, to: Square) -> Move {
        self.find_matching(from, to, None).expect("Illegal move")
    }

    fn expect_matching_with_promotion(&self, from: Square, to: Square, promotion: Option<PromotionPieceKind>) -> Move {
        self.find_matching(from, to, promotion).expect("Illegal move")
    }
}

//    Layout                                    Flags
//
//    ┌──────┐                                    Quiet move (Capture bit = 0, Promotion bit = 0)
//  0 │      │ ─┐
//    ├──────┤  │                                   ┌──────┐
//    ~~~~~~~~  ├── Source square                   │      │ ─── Castle bit
//    ├──────┤  │                                   ├──────┤
//  5 │      │ ─┘                                   │      │ ─── Castle side if castling, otherwise double push
//    ├──────┤                                      └──────┘
//  6 │      │ ─┐
//    ├──────┤  │                                 Capture move (Capture bit = 1, Promotion bit = 0)
//    ~~~~~~~~  ├── Destination square
//    ├──────┤  │                                   ┌──────┐
// 11 │      │ ─┘                                   │      │ ─── En passant bit
//    ├──────┤                                      ├──────┤
// 12 │      │ ──── Capture bit                     xxxxxxxx ─── Unused
//    ├──────┤                                      └──────┘
// 13 │      │ ──── Promotion bit
//    ├──────┤                                    Promotion move (Capture bit = any, Promotion bit = 1)
// 14 │      │ ─┐
//    ├──────┤  ├── Additional flags                00 - Queen      10 - Knight
// 15 │      │ ─┘                                   01 - Rook       11 - Bishop
//    └──────┘

#[derive(PartialEq, Eq, Clone, Copy, Hash)]
pub struct Move(NonZeroU16);

const FROM_MASK: u16 = 0b0000_0000_0011_1111;
const TO_MASK: u16 = 0b0000_1111_1100_0000;

#[repr(u8)]
#[derive(PartialEq, Eq)]
pub enum Flags {
    Quiet = 0b0000,
    CastleKingside = flag_bits(true, false),
    CastleQueenside = flag_bits(true, true),
    DoublePush = flag_bits(false, true),
    Capture = CAPTURE_FLAG_BIT,
    EnPassant = CAPTURE_FLAG_BIT | flag_bits(true, false),
    PromoteToBishop = PROMOTION_FLAG_BIT | flag_bits(false, false),
    PromoteToKnight = PROMOTION_FLAG_BIT | flag_bits(false, true),
    PromoteToRook = PROMOTION_FLAG_BIT | flag_bits(true, false),
    PromoteToQueen = PROMOTION_FLAG_BIT | flag_bits(true, true),
    CaptureAndPromoteToBishop = CAPTURE_FLAG_BIT | PROMOTION_FLAG_BIT | flag_bits(false, false),
    CaptureAndPromoteToKnight = CAPTURE_FLAG_BIT | PROMOTION_FLAG_BIT | flag_bits(false, true),
    CaptureAndPromoteToRook = CAPTURE_FLAG_BIT | PROMOTION_FLAG_BIT | flag_bits(true, false),
    CaptureAndPromoteToQueen = CAPTURE_FLAG_BIT | PROMOTION_FLAG_BIT | flag_bits(true, true),
}

impl Flags {
    // Trick from Simbelmyne - rather than checking individual bits, we can transmute and check everything at once
    fn from_u8(flags: u8) -> Self {
        unsafe { std::mem::transmute::<u8, Self>(flags) }
    }

    #[cfg(test)]
    pub fn are_valid(flags: u8) -> bool {
        use Flags::*;

        flags == Quiet as u8
            || flags == CastleKingside as u8
            || flags == CastleQueenside as u8
            || flags == DoublePush as u8
            || flags == Capture as u8
            || flags == EnPassant as u8
            || flags == PromoteToBishop as u8
            || flags == PromoteToKnight as u8
            || flags == PromoteToRook as u8
            || flags == PromoteToQueen as u8
            || flags == CaptureAndPromoteToBishop as u8
            || flags == CaptureAndPromoteToKnight as u8
            || flags == CaptureAndPromoteToRook as u8
            || flags == CaptureAndPromoteToQueen as u8
    }
}

const CAPTURE_FLAG_BIT: u8 = 0b0001;
const PROMOTION_FLAG_BIT: u8 = 0b0010;

const CAPTURE_BIT_MASK: u16 = 0b0001_0000_0000_0000;
const PROMOTION_BIT_MASK: u16 = 0b0010_0000_0000_0000;

const fn flag_bits(f1: bool, f2: bool) -> u8 {
    ((f1 as u8) << 2) | ((f2 as u8) << 3)
}

const TO_SHIFT: usize = 6;
const FLAGS_SHIFT: usize = 12;

impl Move {
    #[inline]
    const fn new(from: Square, to: Square, flags: Flags) -> Self {
        // It's impossible for us to create a move with '0' data. In order to do that
        // we'd need both the source and destination squares to be A1 (0).
        Self(unsafe {
            NonZeroU16::new_unchecked(
                (from.raw() as u16) | (to.raw() as u16) << TO_SHIFT | ((flags as u16) << FLAGS_SHIFT),
            )
        })
    }

    #[cfg(test)]
    pub fn new_from_bits(bits: u16) -> Self {
        assert_ne!(bits, 0);

        Self(unsafe { NonZeroU16::new_unchecked(bits) })
    }

    #[inline]
    pub const fn quiet(from: Square, to: Square) -> Self {
        Self::new(from, to, Flags::Quiet)
    }

    #[inline]
    pub const fn double_push(from: Square, to: Square) -> Self {
        Self::new(from, to, Flags::DoublePush)
    }

    #[inline]
    pub const fn capture(from: Square, to: Square) -> Self {
        Self::new(from, to, Flags::Capture)
    }

    #[inline]
    pub const fn castles(king: Square, rook: Square, side: CastleSide) -> Self {
        Self::new(
            king,
            rook,
            match side {
                Kingside => Flags::CastleKingside,
                Queenside => Flags::CastleQueenside,
            },
        )
    }

    #[inline]
    pub const fn en_passant(from: Square, to: Square) -> Self {
        Self::new(from, to, Flags::EnPassant)
    }

    #[inline]
    pub const fn push_promotion(from: Square, to: Square, promotion: PromotionPieceKind) -> Self {
        Self::new(
            from,
            to,
            match promotion {
                PromotionPieceKind::Bishop => Flags::PromoteToBishop,
                PromotionPieceKind::Knight => Flags::PromoteToKnight,
                PromotionPieceKind::Rook => Flags::PromoteToRook,
                PromotionPieceKind::Queen => Flags::PromoteToQueen,
            },
        )
    }

    #[inline]
    pub const fn capture_promotion(from: Square, to: Square, promotion: PromotionPieceKind) -> Self {
        Self::new(
            from,
            to,
            match promotion {
                PromotionPieceKind::Bishop => Flags::CaptureAndPromoteToBishop,
                PromotionPieceKind::Knight => Flags::CaptureAndPromoteToKnight,
                PromotionPieceKind::Rook => Flags::CaptureAndPromoteToRook,
                PromotionPieceKind::Queen => Flags::CaptureAndPromoteToQueen,
            },
        )
    }

    #[inline]
    fn data(self) -> u16 {
        self.0.get()
    }

    #[inline]
    pub fn from(self) -> Square {
        Square::from_raw((self.data() & FROM_MASK) as u8)
    }

    #[inline]
    pub fn to(self) -> Square {
        Square::from_raw(((self.data() & TO_MASK) >> TO_SHIFT) as u8)
    }

    #[inline]
    pub fn king_to(self) -> Square {
        match self.castle_side() {
            Some(side) => side.king_dst(self.from().rank()),
            None => self.to(),
        }
    }

    #[inline]
    fn flags(self) -> Flags {
        Flags::from_u8((self.0.get() >> FLAGS_SHIFT) as u8)
    }

    #[inline]
    pub fn is_quiet(self) -> bool {
        !matches!(
            self.flags(),
            Flags::Capture
                | Flags::EnPassant
                | Flags::CaptureAndPromoteToBishop
                | Flags::CaptureAndPromoteToKnight
                | Flags::CaptureAndPromoteToRook
                | Flags::CaptureAndPromoteToQueen
                | Flags::PromoteToQueen
        )
    }

    #[inline]
    pub fn is_capture(self) -> bool {
        (self.data() & CAPTURE_BIT_MASK) == CAPTURE_BIT_MASK
    }

    #[inline]
    pub fn is_promotion(self) -> bool {
        (self.data() & PROMOTION_BIT_MASK) == PROMOTION_BIT_MASK
    }

    #[inline]
    pub fn promotion(self) -> Option<PromotionPieceKind> {
        use PromotionPieceKind::*;

        match self.flags() {
            Flags::PromoteToBishop | Flags::CaptureAndPromoteToBishop => Some(Bishop),
            Flags::PromoteToKnight | Flags::CaptureAndPromoteToKnight => Some(Knight),
            Flags::PromoteToRook | Flags::CaptureAndPromoteToRook => Some(Rook),
            Flags::PromoteToQueen | Flags::CaptureAndPromoteToQueen => Some(Queen),
            _ => None,
        }
    }

    #[inline]
    pub fn is_en_passant(self) -> bool {
        self.flags() == Flags::EnPassant
    }

    #[inline]
    pub fn is_double_push(self) -> bool {
        self.flags() == Flags::DoublePush
    }

    #[inline]
    pub fn is_castling(self) -> bool {
        self.data() & (0b0111 << FLAGS_SHIFT) == (Flags::CastleKingside as u16) << FLAGS_SHIFT
    }

    #[inline]
    pub fn castle_side(self) -> Option<CastleSide> {
        if !self.is_castling() {
            None
        } else if self.flags() == Flags::CastleKingside {
            Some(Kingside)
        } else {
            Some(Queenside)
        }
    }
}

impl std::fmt::Debug for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}{}{}",
            self.from().notation(),
            self.to().notation(),
            match self.promotion() {
                Some(piece) => match piece {
                    PromotionPieceKind::Knight => "n",
                    PromotionPieceKind::Bishop => "b",
                    PromotionPieceKind::Rook => "r",
                    PromotionPieceKind::Queen => "q",
                },
                None => "",
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_move_size() {
        assert_eq!(size_of::<Move>(), 2);
    }

    #[test]
    fn check_move_size_is_same_as_option_move_size() {
        assert_eq!(size_of::<Move>(), size_of::<Option<Move>>());
    }

    #[test]
    fn test_quiet() {
        let mv = Move::quiet(A1, B1);
        assert_eq!(mv.from(), A1);
        assert_eq!(mv.to(), B1);
        assert!(mv.is_quiet());
        assert!(mv.promotion().is_none());
        assert!(!mv.is_capture());
        assert!(!mv.is_castling());
        assert!(!mv.is_en_passant());
    }

    #[test]
    fn test_double_push() {
        let mv = Move::double_push(A2, A4);
        assert_eq!(mv.from(), A2);
        assert_eq!(mv.to(), A4);
        assert!(mv.is_quiet());
        assert!(mv.promotion().is_none());
        assert!(!mv.is_capture());
        assert!(!mv.is_castling());
        assert!(!mv.is_en_passant());
        assert!(mv.is_double_push());
    }

    #[test]
    fn test_non_capture_tactical_promotion() {
        let mv = Move::push_promotion(A1, B1, PromotionPieceKind::Queen);
        assert_eq!(mv.promotion(), Some(PromotionPieceKind::Queen));
        assert!(!mv.is_quiet());
        assert!(!mv.is_capture());
        assert!(!mv.is_castling());
        assert!(!mv.is_en_passant());
    }

    #[test]
    fn test_non_capture_quiet_promotion() {
        let mv = Move::push_promotion(A1, B1, PromotionPieceKind::Bishop);
        assert_eq!(mv.promotion(), Some(PromotionPieceKind::Bishop));
        assert!(mv.is_quiet());
        assert!(!mv.is_capture());
        assert!(!mv.is_castling());
        assert!(!mv.is_en_passant());
    }

    #[test]
    fn test_capture() {
        let mv = Move::capture(A1, B1);
        assert!(mv.promotion().is_none());
        assert!(!mv.is_quiet());
        assert!(mv.is_capture());
        assert!(!mv.is_castling());
        assert!(!mv.is_en_passant());
    }

    #[test]
    fn test_capture_promotion() {
        let mv = Move::capture_promotion(A1, B1, PromotionPieceKind::Queen);
        assert_eq!(mv.promotion(), Some(PromotionPieceKind::Queen));
        assert!(!mv.is_quiet());
        assert!(mv.is_capture());
        assert!(!mv.is_castling());
        assert!(!mv.is_en_passant());
    }

    #[test]
    fn test_castles() {
        for (rook, side, destination) in [(H1, Kingside, G1), (A1, Queenside, C1)] {
            let mv = Move::castles(E1, rook, side);
            assert_eq!(mv.to(), rook);
            assert_eq!(mv.king_to(), destination);
            assert_eq!(mv.castle_side(), Some(side));
            assert!(mv.is_quiet());
            assert!(mv.promotion().is_none());
            assert!(!mv.is_capture());
            assert!(mv.is_castling());
            assert!(!mv.is_double_push());
            assert!(!mv.is_en_passant());
        }
    }

    #[test]
    fn test_en_passant() {
        let mv = Move::en_passant(A1, B1);
        assert!(!mv.is_quiet());
        assert!(mv.promotion().is_none());
        assert!(mv.is_capture());
        assert!(!mv.is_castling());
        assert!(mv.is_en_passant());
    }
}
