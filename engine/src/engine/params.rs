#![allow(non_upper_case_globals, reason = "Looks nicer")]

use crate::engine::tuning::parameters;

#[rustfmt::skip]
parameters!(
    // Search
    aspiration_window_size: i32 = 15 [10..30];
    aspiration_min_depth: u8 = 5 [3..10];
    aspiration_max_reduction: u8 = 3 [2..10] c_end = 0.35;

    // Whole node techniques
    hindsight_extension_depth: u8 = 2 [1..8];
    hindsight_extension_margin: i32 = 80 [32..256];

    reverse_futility_prune_depth_margin: i32 = 111 [16..256];
    reverse_futility_prune_improving_margin: i32 = 90 [16..256];
    reverse_futility_prune_depth: u8 = 5 [2..10];

    razoring_margin: i32 = 450 [8..768] c_end = 25.0;
    razoring_depth: u8 = 5 [2..10];

    null_move_pruning_margin: i32 = 61 [16..512] c_end = 10.0;
    null_move_pruning_base_reduction: u8 = 5 [2..10];
    null_move_pruning_reduction_factor: u8 = 5 [2..10];

    iir_depth: u8 = 3 [2..10];

    probcut_depth_diff: u8 = 2 [1..8];
    probcut_margin: i32 = 379 [128..1024];

    singular_extension_depth: u8 = 5 [2..10];
    singular_extension_entry_depth_delta: u8 = 3 [2..10];
    singular_extension_margin: i32 = 2 [1..10] c_end = 0.35;
    double_extension_margin: i32 = 18 [2..32];
    double_extension_max: u8 = 5 [2..10];

    // Move loop techniques
    futility_prune_base_value: i32 = 504 [128..1024];
    futility_prune_depth_multiplier: i32 = 148 [8..256];
    futility_prune_depth: u8 = 8 [4..12];

    history_prune_depth: u8 = 4 [2..16];
    history_prune_offset: i32 = 128 [-2048..2048] c_end = 100.0;
    history_prune_margin: i32 = -3104 [-8192..-1024];

    see_quiet_margin: i32 = -45 [-256..-8];
    see_capture_margin: i32 = -235 [-512..-8] c_end = 12.0;
    see_prune_history_divisor: i32 = 12 [8..128] c_end = 1.0;
    see_prune_depth: u8 = 10 [2..16];

    lmp_depth: u8 = 6 [1..10];
    lmp_move_threshold: u8 = 6 [2..16];

    tactical_lmr_base: i32 = 19 [-64..256] c_end = 4.0;
    tactical_lmr_factor: i32 = 242 [64..1028] c_end = 10.0;
    quiet_lmr_base: i32 = 30 [-64..256] c_end = 4.0;
    quiet_lmr_factor: i32 = 209 [64..1028] c_end = 10.0;
    lmr_start_depth: u8 = 2 [1..8];
    lmr_move_threshold: u8 = 3 [1..16] c_end = 0.35;

    lmr_cut_node_factor: i32 = 429 [128..2048];
    lmr_is_not_pv_factor: i32 = 881 [128..2048];
    lmr_many_fail_highs_factor: i32 = 834 [128..2048];
    lmr_in_check_factor: i32 = 300 [128..2048] c_end = 64.0;
    lmr_ttpv_factor: i32 = 1162 [128..2048];

    // Quiescence
    quiescence_lmp_move_threshold: u8 = 3 [2..8];
    quiescence_futility_margin: i32 = 429 [64..1024];

    // Move picking
    movepick_direct_check_weight: i32 = 924 [256..4098];

    // Eval
    material_scale_base: i32 = 990 [512..1024] c_end = 12.0;
    material_scale_divisor: i32 = 24 [16..128] c_end = 2.0;

    // SEE
    see_pawn_value: i32 = 246 [128..384] c_end = 10.0;
    see_knight_value: i32 = 669 [450..900] c_end = 25.0;
    see_bishop_value: i32 = 780 [500..1000] c_end = 25.0;
    see_rook_value: i32 = 1114 [800..1500] c_end = 40.0;
    see_queen_value: i32 = 1886 [1500..2600] c_end = 70.0;

    // History
    quiet_history_max_bonus: i32 = 2041 [1..4096] c_end = 100.0;
    quiet_history_bonus_factor: i32 = 638 [1..2048] c_end = 30.0;
    quiet_history_bonus_offset: i32 = 305 [1..2048] c_end = 20.0;
    quiet_history_max_malus: i32 = 2113 [1..4096] c_end = 100.0;
    quiet_history_malus_factor: i32 = 648 [1..2048] c_end = 30.0;
    quiet_history_malus_offset: i32 = 306 [1..2048] c_end = 20.0;

    capture_history_max_bonus: i32 = 2395 [1..4096] c_end = 100.0;
    capture_history_bonus_factor: i32 = 666 [1..2048] c_end = 30.0;
    capture_history_bonus_offset: i32 = 256 [1..2048] c_end = 20.0;
    capture_history_max_malus: i32 = 2402 [1..4096] c_end = 100.0;
    capture_history_malus_factor: i32 = 678 [1..2048] c_end = 30.0;
    capture_history_malus_offset: i32 = 246 [1..2048] c_end = 20.0;

    continuation_history_max_bonus: i32 = 1309 [1..4096] c_end = 75.0;
    continuation_history_bonus_factor: i32 = 414 [1..2048] c_end = 25.0;
    continuation_history_bonus_offset: i32 = 82 [1..2048] c_end = 8.0;
    continuation_history_max_malus: i32 = 1329 [1..4096] c_end = 75.0;
    continuation_history_malus_factor: i32 = 390 [1..2048] c_end = 25.0;
    continuation_history_malus_offset: i32 = 87 [1..2048] c_end = 8.0;

    pawn_correction_history_weight: i32 = 196 [48..256];
    major_correction_history_weight: i32 = 105 [48..256];
    minor_correction_history_weight: i32 = 180 [48..256];
    non_pawn_correction_history_weight: i32 = 98 [48..256];
    threat_correction_history_weight: i32 = 150 [48..256];
    one_ply_contcorrhist_weight: i32 = 151 [48..256];
    two_ply_contcorrhist_weight: i32 = 149 [48..256];

    thread_vote_offset: i32 = 25 [2..32];

    // Time Management
    default_moves_to_go: u32 = 20 [8..32];

    increment_to_use: u32 = 800 [10..1000];
    soft_time_multiplier: u32 = 700 [10..1000];
    hard_time_multiplier: u32 = 500 [10..1000];

    best_move_tm_base: u32 = 2016 [10..5120];
    best_move_tm_multiplier: u32 = 500 [10..5120];
    best_move_tm_min: u32 = 750 [10..1000];

    score_stability_diff: i32 = 40 [10..50];
    score_stability_tm_base: u32 = 1146 [10..5120];
    score_stability_tm_multiplier: u32 = 45 [10..5120];
    score_stability_tm_min: u32 = 850 [10..1000];

    node_tm_base: u32 = 2630 [10..5120];
    node_tm_multiplier: u32 = 1700 [10..5120];
    node_tm_min: u32 = 900 [10..1000];
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::uci::options::UciOptionType;

    #[cfg(feature = "spsa")]
    #[test]
    fn test_spsa_c_end() {
        assert!((spsa_c_end("see_pawn_value", 128, 384) - 10.0).abs() < f64::EPSILON);
        assert!((spsa_c_end("see_quiet_margin", -256, -8) - 12.4).abs() < f64::EPSILON);
    }

    #[test]
    fn test_param_bounds() {
        let params = spsa_params();

        for param in params {
            match param.t {
                UciOptionType::Spin { default, min, max, .. } => {
                    assert!(default >= min, "{} is less than its min, {}", param.name, min);
                    assert!(default <= max, "{} is greater than its min, {}", param.name, max);
                }
                UciOptionType::Check { .. } | UciOptionType::String { .. } | UciOptionType::Button { .. } => {}
            }
        }
    }
}
