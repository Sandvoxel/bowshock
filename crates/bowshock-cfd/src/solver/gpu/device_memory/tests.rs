use super::*;

const MIB: f64 = (1u64 << 20) as f64;

/// The estimate reproduces the measured peaks from above (the Finner sector at 0.69 to 6.8 M cells, 1.9 to 14.7 GiB, and the 1.35 M half domain, f32 with SST) within
/// 20 %, is a staircase in the cells (the power-of-two size classes of Luma) and orders the settings: more `sub_iters`, double-float state and the SST terms cost, Euler saves.
#[test]
fn the_device_estimate_bounds_the_measured_peaks() {
    let est = |cells: usize, prec, sub, rans| device_bytes3(cells, prec, sub, rans) as f64 / MIB;
    // (cells, process peak MiB, `fast_peak`): the 3090 jobs `1-20261119-132953-27426` (688 k, 825 k, 1.35 M, 2.16 M, 4.8 M, 6.8 M), the 3080L `0-20261119-142733-17544` (3.29 M)
    for (cells, peak) in
        [(687_960usize, 1890.0), (824_850, 1954.0), (1_350_048, 3490.0), (2_155_608, 6370.0), (3_290_496, 6562.0), (4_823_000, 13474.0), (6_802_432, 15010.0)]
    {
        let e = est(cells, Precision::F32, 2, true);
        assert!(e >= peak, "{cells} cells peak at {peak} MiB, estimated {e}");
        assert!(e < peak * 1.2, "{cells} cells: the estimate {e} MiB is not within 20 % of the measurement {peak}");
    }
    // double-float 9858, Euler 5056, `sub_iters` 5 / 1 6758 / 6048 MiB at 2.16 M cells
    assert!(est(2_155_608, Precision::Extended, 2, true) >= 9858.0);
    assert!(est(2_155_608, Precision::F32, 2, false) >= 5056.0);
    assert!(est(2_155_608, Precision::F32, 5, true) >= 6758.0);
    assert!(est(2_155_608, Precision::F32, 1, true) >= 6048.0);
    // the staircase: the classes of 2^23 hold 4.8 M and 8.4 M cells at nearly the same estimate, one more cell above a power of two is a step
    assert!(est(8_388_608, Precision::F32, 2, true) < 1.25 * est(4_823_000, Precision::F32, 2, true));
    assert!(est(4_194_305, Precision::F32, 2, true) > 1.3 * est(4_194_304, Precision::F32, 2, true));
    let a = device_bytes3(1_000_000, Precision::F32, 2, true);
    assert!(device_bytes3(1_000_000, Precision::F32, 5, true) > a);
    assert!(device_bytes3(1_000_000, Precision::Extended, 2, true) > a);
    assert!(device_bytes3(1_000_000, Precision::F32, 2, false) < a);
    assert_eq!(device_bytes3(1_000_000, Precision::F32, 1, true), a);
}
