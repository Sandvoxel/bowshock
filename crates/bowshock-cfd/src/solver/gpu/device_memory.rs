use super::Precision;

/// Peak device memory of a [`GpuSolver3`] (f32, SST, `sub_iters` 2): `CONTEXT + PER_CELL * n + PER_CLASS_CELL * n.next_power_of_two()`, fitted to nvidia-smi peaks of the Finner sector
/// (0.69 to 6.8 M cells, 3090 and 3080 Laptop; +0 to +15 %), a staircase because Luma allocates power-of-two size classes. `sub_iters` 1 / 5: 96 / 108 %, double-float 157 %, Euler 80 %.
const CONTEXT_BYTES3: u64 = 300 << 20;
const BYTES_PER_CELL3: f64 = 850.0;
const BYTES_PER_CLASS_CELL3: f64 = 1200.0;
const SUB_ITER_FACTOR3: f64 = 0.03;
const EXTENDED_FACTOR3: f64 = 1.6;
const EULER_FACTOR3: f64 = 0.82;

/// The device memory (bytes) a 3D solver of `cells` cells needs at its peak, which is the trace of its loop (persistent arrays, the plan Luma keeps and the intermediates of the step while
/// they are recorded). A staircase in the cells (see above), an upper bound of everything measured; `sub_iters` above 2 and `Precision::Extended` raise it, a solver without the SST terms lowers it.
pub fn device_bytes3(cells: usize, prec: Precision, sub_iters: usize, rans: bool) -> u64 {
    let mut variable = BYTES_PER_CELL3 * cells as f64 + BYTES_PER_CLASS_CELL3 * cells.next_power_of_two() as f64;
    variable *= 1.0 + SUB_ITER_FACTOR3 * sub_iters.saturating_sub(2) as f64;
    if prec == Precision::Extended {
        variable *= EXTENDED_FACTOR3;
    }
    if !rans {
        variable *= EULER_FACTOR3;
    }
    CONTEXT_BYTES3 + variable as u64
}

#[cfg(test)]
mod tests;
