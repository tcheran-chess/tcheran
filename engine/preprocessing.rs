use std::{fs, path::PathBuf};

use crate::{
    ATTACKS_TABLE_SIZE, BISHOP_MAGICS, BISHOP_SHIFT, INPUT_BUCKETS, L1, L2, L3, Network, OUTPUT_BUCKETS, PSQT_FEATURES,
    ROOK_MAGICS, ROOK_SHIFT, THREAT_FEATURES,
};

#[repr(C, align(64))]
pub struct RawNetwork {
    pub l0_psqt_weights: [[[i16; L1]; PSQT_FEATURES]; INPUT_BUCKETS],
    pub l0_threat_weights: [[i8; L1]; THREAT_FEATURES],
    pub l0_biases: [i16; L1],
    pub l1_weights: [[[i8; L2]; OUTPUT_BUCKETS]; L1],
    pub l1_biases: [[i32; L2]; OUTPUT_BUCKETS],
    pub l2_weights: [[[i32; L3]; OUTPUT_BUCKETS]; L2 * 2],
    pub l2_biases: [[i32; L3]; OUTPUT_BUCKETS],
    pub l3_weights: [[i32; OUTPUT_BUCKETS]; L3],
    pub l3_biases: [i32; OUTPUT_BUCKETS],
}

// Set this to true for generating permutations for new nets
const DISABLE_SPARSITY_PERMUTATION: bool = false;

const L0_ACTIVATIONS: [usize; L1 / 2] = [
    806176, 1040943, 1010122, 1405321, 2730401, 726667, 1931042, 537301, 133470, 857000, 1228586, 700896, 921843,
    825356, 3333130, 892036, 1132716, 1774462, 637518, 963800, 713693, 3178908, 1992482, 1454576, 967365, 502599,
    5584318, 740271, 1084179, 3280986, 1387291, 1466264, 1276054, 282550, 404175, 3355984, 1605775, 969145, 7208944,
    511291, 336122, 1112373, 2701418, 935716, 1639523, 465356, 964189, 1536318, 1213778, 2102703, 1115646, 1084700,
    1258527, 248816, 881432, 1033951, 639410, 7264094, 512524, 259924, 2320552, 1158895, 499707, 1776070, 1362882,
    760320, 1396644, 362730, 2102714, 1407079, 1469926, 721415, 1169249, 627261, 534780, 2138484, 980940, 486837,
    1335154, 1709088, 1871085, 1535647, 1064213, 1282924, 1580567, 456213, 1408748, 1146813, 1167648, 1242753, 669776,
    426282, 1557346, 413631, 142466, 2149192, 634007, 3081748, 1182254, 796965, 1509058, 1460787, 469151, 1769116,
    1002920, 1450787, 724214, 1138700, 1267515, 2680831, 741694, 2203631, 702990, 1336811, 2072794, 1528171, 1231429,
    951780, 3151945, 553440, 656984, 1946401, 2356976, 818549, 928485, 1254782, 1038064, 790341, 1970673, 1780228,
    2694103, 977824, 1848067, 1964165, 5671909, 5640986, 619061, 1712438, 1629015, 1938068, 2466608, 2719964, 1452767,
    1330023, 592346, 593380, 1150767, 2344959, 1208601, 1302348, 1472506, 605108, 1671063, 2747073, 1064925, 1082895,
    988553, 2271627, 637188, 1715786, 261701, 1208493, 2600057, 1961727, 3333891, 2448844, 270635, 5252736, 2235634,
    1313089, 1130285, 874476, 952106, 1285057, 2865228, 1464499, 1110871, 967890, 1641401, 926275, 596804, 595586,
    944786, 475203, 2265998, 1116242, 654834, 942531, 1621352, 4012339, 1139267, 694213, 1097504, 1317843, 2526200,
    989681, 743940, 3934121, 5042633, 2188330, 1636138, 287786, 2219978, 1285116, 468198, 457583, 634528, 1179235,
    2171393, 366370, 561821, 2549008, 7444769, 100418, 713303, 720784, 1893118, 2392920, 653063, 2701902, 1188449,
    452234, 2989189, 2304080, 2465514, 304682, 229420, 1347587, 2458723, 609992, 1028935, 1621707, 1833673, 1558407,
    377529, 1339981, 2067705, 1419943, 1160942, 1128915, 2356631, 1576274, 2287625, 1720189, 1325639, 988623, 1286537,
    5262091, 118193, 410770, 1659810, 994820, 570094, 2398952, 571825, 2799446,
];

pub fn preprocess(src: &RawNetwork, dst: &mut Network) {
    let sparsity_permutation_indices = {
        let mut indices: [usize; L1 / 2] = std::array::from_fn(|i| i);

        if !DISABLE_SPARSITY_PERMUTATION {
            indices.sort_by(|&a, &b| L0_ACTIVATIONS[b].cmp(&L0_ACTIVATIONS[a]));
        }

        indices
    };

    unsafe {
        for (dst_bucket, src_bucket) in dst.l0_psqt_weights.iter_mut().zip(src.l0_psqt_weights.iter()) {
            for (src_row, dst_row) in src_bucket.iter().zip(dst_bucket.iter_mut()) {
                for (dst_idx, &src_idx) in sparsity_permutation_indices.iter().enumerate() {
                    dst_row[dst_idx] = src_row[src_idx];
                    dst_row[dst_idx + L1 / 2] = src_row[src_idx + L1 / 2];
                }
            }
        }

        for (dst_row, src_row) in dst.l0_threat_weights.iter_mut().zip(src.l0_threat_weights.iter()) {
            for (dst_idx, &src_idx) in sparsity_permutation_indices.iter().enumerate() {
                dst_row[dst_idx] = src_row[src_idx];
                dst_row[dst_idx + L1 / 2] = src_row[src_idx + L1 / 2];
            }
        }

        for (dst_idx, &src_idx) in sparsity_permutation_indices.iter().enumerate() {
            dst.l0_biases[dst_idx] = src.l0_biases[src_idx];
            dst.l0_biases[dst_idx + L1 / 2] = src.l0_biases[src_idx + L1 / 2];
        }

        for bucket in 0..OUTPUT_BUCKETS {
            for (dst_input_idx, &src_input_idx) in sparsity_permutation_indices.iter().enumerate() {
                for half in 0..2 {
                    let dst_idx = dst_input_idx + half * (L1 / 2);
                    let src_idx = src_input_idx + half * (L1 / 2);

                    let in_block = dst_idx / 4;
                    let k = dst_idx % 4;

                    for output_idx in 0..L2 {
                        dst.l1_weights[bucket][in_block][output_idx * 4 + k] =
                            src.l1_weights[src_idx][bucket][output_idx];
                    }
                }
            }
        }

        std::ptr::copy_nonoverlapping(&raw const src.l1_biases, &raw mut dst.l1_biases, 1);

        for bucket in 0..OUTPUT_BUCKETS {
            for l2 in 0..L2 * 2 {
                for l3 in 0..L3 {
                    dst.l2_weights[bucket][l2][l3] = src.l2_weights[l2][bucket][l3];
                }
            }
        }

        std::ptr::copy_nonoverlapping(&raw const src.l2_biases, &raw mut dst.l2_biases, 1);

        for bucket in 0..OUTPUT_BUCKETS {
            for l3 in 0..L3 {
                dst.l3_weights[bucket][l3] = src.l3_weights[l3][bucket];
            }
        }

        std::ptr::copy_nonoverlapping(&raw const src.l3_biases, &raw mut dst.l3_biases, 1);
    }
}

pub fn init_magics() {
    let rook_offsets = &[(1, 0), (0, 1), (-1, 0), (0, -1)];
    let bishop_offsets = &[(1, 1), (-1, 1), (-1, -1), (1, -1)];

    let rook_not_masks = generate_not_masks(rook_offsets);
    let bishop_not_masks = generate_not_masks(bishop_offsets);

    let mut table = vec![0_u64; ATTACKS_TABLE_SIZE];
    fill_attacks(&mut table, &ROOK_MAGICS, &rook_not_masks, rook_offsets, ROOK_SHIFT);
    fill_attacks(&mut table, &BISHOP_MAGICS, &bishop_not_masks, bishop_offsets, BISHOP_SHIFT);

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::write(out_dir.join("magics.bin"), to_raw_bytes(&table)).unwrap();
    fs::write(out_dir.join("rook_not_masks.bin"), to_raw_bytes(&rook_not_masks)).unwrap();
    fs::write(out_dir.join("bishop_not_masks.bin"), to_raw_bytes(&bishop_not_masks)).unwrap();
    println!("cargo:rerun-if-changed=src/chess/moves/tables/magic_consts.rs");
}

fn generate_not_masks(directions: &[(i8, i8)]) -> [u64; 64] {
    std::array::from_fn(|square| {
        let rank = (square / 8) as i8;
        let file = (square % 8) as i8;

        let mut end_mask = 0_u64;

        if file != 0 {
            end_mask |= file_mask(0);
        }
        if file != 7 {
            end_mask |= file_mask(7);
        }
        if rank != 0 {
            end_mask |= rank_mask(0);
        }
        if rank != 7 {
            end_mask |= rank_mask(7);
        }

        !(sliding_attacks(square, 0, directions) & !end_mask)
    })
}

fn fill_attacks(
    table: &mut [u64],
    magics: &[(u64, usize)],
    not_masks: &[u64; 64],
    directions: &[(i8, i8)],
    shift: usize,
) {
    for (square, &(magic, base_index)) in magics.iter().enumerate() {
        let not_mask = not_masks[square];
        let occupancy_mask = !not_mask;
        let mut blockers = 0_u64;

        loop {
            blockers = blockers.wrapping_sub(occupancy_mask) & occupancy_mask;
            let subset_index = (blockers | not_mask).wrapping_mul(magic) >> (64 - shift);
            let table_index = base_index + subset_index as usize;
            table[table_index] = sliding_attacks(square, blockers, directions);

            if blockers == 0 {
                break;
            }
        }
    }
}

fn sliding_attacks(square: usize, blockers: u64, directions: &[(i8, i8)]) -> u64 {
    let rank = (square / 8) as i8;
    let file = (square % 8) as i8;
    let mut attacks = 0_u64;

    for &(rank_step, file_step) in directions {
        let (mut next_rank, mut next_file) = (rank, file);
        loop {
            next_rank += rank_step;
            next_file += file_step;
            if !inside_board(next_rank, next_file) {
                break;
            }

            let next_square = square_bb(next_rank, next_file);
            attacks |= next_square;
            if blockers & next_square != 0 {
                break;
            }
        }
    }

    attacks
}

const fn inside_board(rank: i8, file: i8) -> bool {
    rank >= 0 && rank < 8 && file >= 0 && file < 8
}

const fn square_bb(rank: i8, file: i8) -> u64 {
    1_u64 << (rank as usize * 8 + file as usize)
}

const fn file_mask(file: usize) -> u64 {
    0x0101_0101_0101_0101_u64 << file
}

const fn rank_mask(rank: usize) -> u64 {
    0xFF_u64 << (rank * 8)
}

fn to_raw_bytes(values: &[u64]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(size_of_val(values));
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}
