//! The curves a sample is read by (`nativeshvc/src/dsp/curve.c`): the DSP's
//! four-value bell, sharply ended at the end of the sample's own sound or at
//! half the DSP's rate, and a flat curve for the noise wave.
//!
//! `curve_soft(rate, between)` returns the 32 weights round the place for a
//! voice going `rate` values per frame; `curve_flat(between)` returns the 32
//! weights of the unsmoothed bell. The weights always sum to about 1.

use std::f64::consts::PI;
use std::sync::OnceLock;

/// Number of weights round the place a sample is read at.
pub const CURVE_TAPS: usize = 32;
/// The first weight is the value this many before the place.
pub const CURVE_BEFORE: usize = 15;

/// Number of soft curves (ended from 0.5 to 1.25 cycles a value).
const ENDS: usize = 13;
/// Step between soft curve ends, in cycles a value.
const END_STEP: f64 = 0.0625;
/// The DSP's table: places between two values.
const PHASES: usize = 512;
/// Every eighth place of the fine table is enough to join smooth curves.
const SKIP: i32 = 8;
/// Values either side of the place used to build the table.
const REACH: usize = 14;
const FINE: usize = 256;
const PASS: usize = REACH * FINE;

/// The console DSP's fixed Gaussian table (hardware constant, not game data).
const GAUSS: [i16; 512] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2,
    2, 2, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 5, 5, 5, 5,
    6, 6, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9, 9, 10, 10, 10,
    11, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15, 15, 16, 16, 17, 17,
    18, 19, 19, 20, 20, 21, 21, 22, 23, 23, 24, 24, 25, 26, 27, 27,
    28, 29, 29, 30, 31, 32, 32, 33, 34, 35, 36, 36, 37, 38, 39, 40,
    41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56,
    58, 59, 60, 61, 62, 64, 65, 66, 67, 69, 70, 71, 73, 74, 76, 77,
    78, 80, 81, 83, 84, 86, 87, 89, 90, 92, 94, 95, 97, 99, 100, 102,
    104, 106, 107, 109, 111, 113, 115, 117, 118, 120, 122, 124, 126, 128, 130, 132,
    134, 137, 139, 141, 143, 145, 147, 150, 152, 154, 156, 159, 161, 163, 166, 168,
    171, 173, 175, 178, 180, 183, 186, 188, 191, 193, 196, 199, 201, 204, 207, 210,
    212, 215, 218, 221, 224, 227, 230, 233, 236, 239, 242, 245, 248, 251, 254, 257,
    260, 263, 267, 270, 273, 276, 280, 283, 286, 290, 293, 297, 300, 304, 307, 311,
    314, 318, 321, 325, 328, 332, 336, 339, 343, 347, 351, 354, 358, 362, 366, 370,
    374, 378, 381, 385, 389, 393, 397, 401, 405, 410, 414, 418, 422, 426, 430, 434,
    439, 443, 447, 451, 456, 460, 464, 469, 473, 477, 482, 486, 491, 495, 499, 504,
    508, 513, 517, 522, 527, 531, 536, 540, 545, 550, 554, 559, 563, 568, 573, 577,
    582, 587, 592, 596, 601, 606, 611, 615, 620, 625, 630, 635, 640, 644, 649, 654,
    659, 664, 669, 674, 678, 683, 688, 693, 698, 703, 708, 713, 718, 723, 728, 732,
    737, 742, 747, 752, 757, 762, 767, 772, 777, 782, 787, 792, 797, 802, 806, 811,
    816, 821, 826, 831, 836, 841, 846, 851, 855, 860, 865, 870, 875, 880, 884, 889,
    894, 899, 904, 908, 913, 918, 923, 927, 932, 937, 941, 946, 951, 955, 960, 965,
    969, 974, 978, 983, 988, 992, 997, 1001, 1005, 1010, 1014, 1019, 1023, 1027, 1032, 1036,
    1040, 1045, 1049, 1053, 1057, 1061, 1066, 1070, 1074, 1078, 1082, 1086, 1090, 1094, 1098, 1102,
    1106, 1109, 1113, 1117, 1121, 1125, 1128, 1132, 1136, 1139, 1143, 1146, 1150, 1153, 1157, 1160,
    1164, 1167, 1170, 1174, 1177, 1180, 1183, 1186, 1190, 1193, 1196, 1199, 1202, 1205, 1207, 1210,
    1213, 1216, 1219, 1221, 1224, 1227, 1229, 1232, 1234, 1237, 1239, 1241, 1244, 1246, 1248, 1251,
    1253, 1255, 1257, 1259, 1261, 1263, 1265, 1267, 1269, 1270, 1272, 1274, 1275, 1277, 1279, 1280,
    1282, 1283, 1284, 1286, 1287, 1288, 1290, 1291, 1292, 1293, 1294, 1295, 1296, 1297, 1297, 1298,
    1299, 1300, 1300, 1301, 1302, 1302, 1303, 1303, 1303, 1304, 1304, 1304, 1304, 1304, 1305, 1305,
];

struct CurveData {
    soft: Vec<[f32; CURVE_TAPS]>,
    flat: Vec<[f32; CURVE_TAPS]>,
}

static CURVES: OnceLock<CurveData> = OnceLock::new();

/// Modified Bessel function of the first kind, order 0.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0f64;
    let mut term = 1.0f64;
    for k in 1..30 {
        let q = x / (2.0 * k as f64);
        term *= q * q;
        sum += term;
    }
    sum
}

/// A low pass that ends at `end` cycles a value, at `x` values from its
/// middle; `reach` is where its window ends.
fn low_pass(x: f64, end: f64, reach: f64) -> f64 {
    const BETA: f64 = 5.0;
    let u = x / reach;
    if u.abs() >= 1.0 {
        return 0.0;
    }
    let core = if x.abs() < 1e-9 {
        2.0 * end
    } else {
        (2.0 * PI * end * x).sin() / (PI * x)
    };
    let window = bessel_i0(BETA * (1.0 - u * u).sqrt()) / bessel_i0(BETA);
    core * window
}

/// Normalizes the 32 weights to sum to 1.
fn even_out(weights: &mut [f32; CURVE_TAPS]) {
    let mut sum = 0.0f64;
    for &w in weights.iter() {
        sum += w as f64;
    }
    for w in weights.iter_mut() {
        *w = (*w as f64 / sum) as f32;
    }
}

fn build_curves() -> CurveData {
    let mut soft = vec![[0.0f32; CURVE_TAPS]; ENDS * (PHASES + 1)];
    let mut flat = vec![[0.0f32; CURVE_TAPS]; PHASES + 1];
    let mut pass = vec![0.0f64; 2 * PASS + 1];

    for e in 0..ENDS {
        let end = 0.5 + e as f64 * END_STEP;
        for (index, value) in pass.iter_mut().enumerate() {
            let u = index as i64 - PASS as i64;
            *value = low_pass(u as f64 / FINE as f64, end, REACH as f64);
        }
        for p in 0..=PHASES {
            let mut weights = [0.0f32; CURVE_TAPS];
            for (k, weight) in weights.iter_mut().enumerate() {
                // The place less the value's, in FINE's steps: between two of
                // them where p is odd.
                let at2 = p as i32 - (k as i32 - CURVE_BEFORE as i32) * 2 * FINE as i32;
                let at = at2 >> 1;
                let part = (at2 & 1) as f64 * 0.5;
                let mut sum = 0.0f64;
                let mut u = -2 * FINE as i32 + SKIP;
                while u < 2 * FINE as i32 {
                    let i = at - u + PASS as i32;
                    if i >= 0 && i < (2 * PASS) as i32 {
                        let index = i as usize;
                        let g = GAUSS[511 - u.unsigned_abs() as usize] as f64;
                        sum += g * (pass[index] + (pass[index + 1] - pass[index]) * part);
                    }
                    u += SKIP;
                }
                *weight = sum as f32;
            }
            even_out(&mut weights);
            soft[e * (PHASES + 1) + p] = weights;
        }
    }

    for (p, entry) in flat.iter_mut().enumerate() {
        let mut weights = [0.0f32; CURVE_TAPS];
        for (k, weight) in weights.iter_mut().enumerate() {
            let x = p as f64 / PHASES as f64 - (k as i64 - CURVE_BEFORE as i64) as f64;
            *weight = low_pass(x, 0.5, 16.0) as f32;
        }
        even_out(&mut weights);
        *entry = weights;
    }

    CurveData { soft, flat }
}

fn curves() -> &'static CurveData {
    CURVES.get_or_init(build_curves)
}

fn phase_index(between: f32) -> usize {
    let phase = (between * PHASES as f32 + 0.5f32) as i32;
    phase.clamp(0, PHASES as i32) as usize
}

/// Softened weights as the DSP softens them, for a voice that goes `rate`
/// values on in a frame of the DSP's; `between` is 0 to 1.
#[must_use]
pub fn curve_soft(rate: f32, between: f32) -> &'static [f32; CURVE_TAPS] {
    let mut e = 0usize;
    if rate < 1.0 {
        // The first curve that ends no lower than half the DSP's rate.
        let end = if rate > 0.4 { 0.5 / rate } else { 1.25 };
        let mut found = ((end - 0.5) / END_STEP as f32 - 0.001).ceil() as i32;
        if found < 0 {
            found = 0;
        } else if found >= ENDS as i32 {
            found = ENDS as i32 - 1;
        }
        e = found as usize;
    }
    &curves().soft[e * (PHASES + 1) + phase_index(between)]
}

/// Weights of the plain bell, with nothing taken off.
#[must_use]
pub fn curve_flat(between: f32) -> &'static [f32; CURVE_TAPS] {
    &curves().flat[phase_index(between)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENDPOINT: i32 = CURVE_BEFORE as i32;

    #[test]
    fn flat_weights_sum_to_one_and_interpolate_flat() {
        let zero = curve_flat(0.0);
        assert!((zero.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        let mid = curve_flat(0.5);
        assert!((mid.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        // A flat signal must stay flat: weighted sum equals the input value.
        let flat_signal = [0.75f32; CURVE_TAPS];
        let out_zero: f32 = zero.iter().zip(flat_signal).map(|(w, v)| w * v).sum();
        let out_mid: f32 = mid.iter().zip(flat_signal).map(|(w, v)| w * v).sum();
        assert!((out_zero - 0.75).abs() < 1e-4);
        assert!((out_mid - 0.75).abs() < 1e-4);
    }

    #[test]
    fn flat_is_symmetric_around_the_place() {
        let w = curve_flat(0.0);
        for i in 0..CURVE_TAPS / 2 {
            let a = w[(ENDPOINT as usize) - 1 - i.min(ENDPOINT as usize - 1)];
            let b = w[(ENDPOINT as usize) + 1 + i.min(ENDPOINT as usize - 1)];
            assert!((a - b).abs() < 1e-3, "weights {a} and {b} differ");
        }
        assert!(w[ENDPOINT as usize] > 0.0);
    }

    #[test]
    fn soft_weights_sum_to_one_for_many_rates_and_phases() {
        for &rate in &[0.0f32, 0.01, 0.25, 0.4, 0.5, 0.75, 1.0, 1.5, 4.0] {
            for step in 0..=8 {
                let between = step as f32 / 8.0;
                let w = curve_soft(rate, between);
                let sum: f32 = w.iter().sum();
                assert!(
                    (sum - 1.0).abs() < 1e-3,
                    "rate {rate} between {between} sum {sum}"
                );
            }
        }
    }

    #[test]
    fn slow_rates_attenuate_high_frequencies_more_than_fast() {
        // Alternating +1/-1 sample sits at half the DSP rate.
        let signal: [f32; CURVE_TAPS] = std::array::from_fn(|i| if i % 2 == 0 { 1.0 } else { -1.0 });
        let slow = curve_soft(0.25, 0.5);
        let nyquist: f32 = slow
            .iter()
            .zip(signal)
            .map(|(w, v)| w * v)
            .sum::<f32>()
            .abs();
        let fast = curve_soft(1.0, 0.5);
        let fast_nyquist: f32 = fast
            .iter()
            .zip(signal)
            .map(|(w, v)| w * v)
            .sum::<f32>()
            .abs();
        assert!(nyquist < 0.05, "slow rate leaked {nyquist}");
        assert!(fast_nyquist > nyquist);
    }

    #[test]
    fn edge_rates_and_phases_do_not_panic() {
        for &rate in &[-1.0f32, 0.0, 0.399, 0.401, 0.9999, 1.0, 100.0, f32::MAX] {
            let w = curve_soft(rate, 0.999_999);
            assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        }
        // Out-of-range phases are clamped to the table rather than panicking.
        let _ = curve_soft(0.5, -2.0);
        let _ = curve_flat(3.0);
    }
}
