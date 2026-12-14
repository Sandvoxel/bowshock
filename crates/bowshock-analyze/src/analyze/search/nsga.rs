//! NSGA-II (Deb et al.) for two minimised objectives with constraint-domination.

use super::rng::Rng;

const CROSSOVER_PROB: f64 = 0.9;
const ETA_CROSSOVER: f64 = 15.0;
const ETA_MUTATION: f64 = 20.0;

#[derive(Clone, Debug)]
pub struct Individual {
    pub x: Vec<f64>,
    pub f: [f64; 2],
    /// Summed constraint violation; 0 is feasible. Non-finite values rank worst.
    pub violation: f64,
}

impl Individual {
    /// Violation as compared: a non-finite violation or objective makes the item infeasible at infinite violation.
    fn effective_violation(&self) -> f64 {
        if self.violation.is_nan() || !self.f.iter().all(|v| v.is_finite()) {
            f64::INFINITY
        } else {
            self.violation.max(0.0)
        }
    }

    fn dominates(&self, other: &Individual) -> bool {
        let (a, b) = (self.effective_violation(), other.effective_violation());
        match (a == 0.0, b == 0.0) {
            (true, true) => self.f[0] <= other.f[0] && self.f[1] <= other.f[1] && (self.f[0] < other.f[0] || self.f[1] < other.f[1]),
            (true, false) => true,
            (false, true) => false,
            (false, false) => a < b,
        }
    }
}

/// Non-dominated sorting by constrained domination; each front lists indices in ascending order.
pub fn fronts(items: &[Individual]) -> Vec<Vec<usize>> {
    let n = items.len();
    let mut dominated_by_count = vec![0usize; n];
    let mut dominates: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in 0..n {
        for j in i + 1..n {
            if items[i].dominates(&items[j]) {
                dominates[i].push(j);
                dominated_by_count[j] += 1;
            } else if items[j].dominates(&items[i]) {
                dominates[j].push(i);
                dominated_by_count[i] += 1;
            }
        }
    }
    let mut out = Vec::new();
    let mut current: Vec<usize> = (0..n).filter(|&i| dominated_by_count[i] == 0).collect();
    while !current.is_empty() {
        let mut next = Vec::new();
        for &i in &current {
            for &j in &dominates[i] {
                dominated_by_count[j] -= 1;
                if dominated_by_count[j] == 0 {
                    next.push(j);
                }
            }
        }
        next.sort_unstable();
        out.push(std::mem::replace(&mut current, next));
    }
    out
}

/// Crowding distance of each member of `front` (same order); boundary members are infinite.
pub fn crowding(items: &[Individual], front: &[usize]) -> Vec<f64> {
    let m = front.len();
    let mut dist = vec![0.0; m];
    for obj in 0..2 {
        let mut order: Vec<usize> = (0..m).collect();
        order.sort_by(|&a, &b| items[front[a]].f[obj].total_cmp(&items[front[b]].f[obj]));
        let (Some(&first), Some(&last)) = (order.first(), order.last()) else { continue };
        dist[first] = f64::INFINITY;
        dist[last] = f64::INFINITY;
        let range = items[front[last]].f[obj] - items[front[first]].f[obj];
        if !(range.is_finite() && range > 0.0) {
            continue;
        }
        for w in order.windows(3) {
            let gap = items[front[w[2]]].f[obj] - items[front[w[0]]].f[obj];
            if gap.is_finite() {
                dist[w[1]] += gap / range;
            }
        }
    }
    dist
}

pub struct Nsga {
    n: usize,
    size: usize,
    rng: Rng,
    pop: Vec<Individual>,
    rank: Vec<usize>,
    crowd: Vec<f64>,
}

impl Nsga {
    pub fn new(n: usize, size: usize, seed: u64) -> Nsga {
        assert!(size >= 4 && size.is_multiple_of(2), "population size must be even and at least 4");
        Nsga { n, size, rng: Rng::new(seed), pop: Vec::new(), rank: Vec::new(), crowd: Vec::new() }
    }

    #[cfg(test)]
    pub fn population(&self) -> &[Individual] {
        &self.pop
    }

    pub fn set_population(&mut self, scored: Vec<Individual>) {
        self.pop = scored;
        self.truncate();
    }

    /// `size` children by binary tournament on (rank, crowding), SBX and polynomial mutation, clamped to the box.
    pub fn offspring(&mut self) -> Vec<Vec<f64>> {
        assert!(!self.pop.is_empty(), "offspring needs a population");
        let mut children = Vec::with_capacity(self.size);
        while children.len() < self.size {
            let a = self.tournament();
            let b = self.tournament();
            let (mut c1, mut c2) = (self.pop[a].x.clone(), self.pop[b].x.clone());
            if self.rng.next_f64() < CROSSOVER_PROB {
                for i in 0..self.n {
                    if self.rng.next_f64() < 0.5 {
                        let (p1, p2) = (c1[i], c2[i]);
                        if (p1 - p2).abs() > 1e-14 {
                            let (lo, hi) = if p1 < p2 { (p1, p2) } else { (p2, p1) };
                            let (q1, q2) = (self.sbx_spread(1.0 + 2.0 * lo / (hi - lo)), self.sbx_spread(1.0 + 2.0 * (1.0 - hi) / (hi - lo)));
                            let (a, b) = (0.5 * ((lo + hi) - q1 * (hi - lo)), 0.5 * ((lo + hi) + q2 * (hi - lo)));
                            if self.rng.next_f64() < 0.5 {
                                (c1[i], c2[i]) = (a, b);
                            } else {
                                (c1[i], c2[i]) = (b, a);
                            }
                        }
                    }
                }
            }
            for child in [&mut c1, &mut c2] {
                for v in child.iter_mut() {
                    if self.rng.next_f64() < 1.0 / self.n as f64 {
                        *v = self.mutate(*v);
                    }
                    *v = v.clamp(0.0, 1.0);
                }
            }
            children.push(c1);
            children.push(c2);
        }
        children
    }

    /// Merges `children` into the population and keeps the best `size` by front, then crowding.
    pub fn select(&mut self, children: Vec<Individual>) {
        self.pop.extend(children);
        self.truncate();
    }

    /// Spread factor of Deb's bounded SBX for a parent at distance ratio `beta` from its bound.
    fn sbx_spread(&mut self, beta: f64) -> f64 {
        let alpha = 2.0 - beta.powf(-(ETA_CROSSOVER + 1.0));
        let u = self.rng.next_f64();
        let power = 1.0 / (ETA_CROSSOVER + 1.0);
        if u <= 1.0 / alpha {
            (u * alpha).powf(power)
        } else {
            (1.0 / (2.0 - u * alpha)).powf(power)
        }
    }

    fn mutate(&mut self, x: f64) -> f64 {
        let r = self.rng.next_f64();
        let power = 1.0 / (ETA_MUTATION + 1.0);
        let delta = if r < 0.5 {
            let v = 2.0 * r + (1.0 - 2.0 * r) * (1.0 - x).powf(ETA_MUTATION + 1.0);
            v.powf(power) - 1.0
        } else {
            let v = 2.0 * (1.0 - r) + 2.0 * (r - 0.5) * x.powf(ETA_MUTATION + 1.0);
            1.0 - v.powf(power)
        };
        x + delta
    }

    fn tournament(&mut self) -> usize {
        let len = self.pop.len();
        let a = (self.rng.next_f64() * len as f64) as usize % len;
        let b = (self.rng.next_f64() * len as f64) as usize % len;
        if (self.rank[b], -self.crowd[b]) < (self.rank[a], -self.crowd[a]) {
            b
        } else {
            a
        }
    }

    /// Environmental selection to `size`, then refresh rank and crowding of the survivors (best first).
    fn truncate(&mut self) {
        if self.pop.len() > self.size {
            let mut keep = Vec::with_capacity(self.size);
            for front in fronts(&self.pop) {
                if keep.len() + front.len() <= self.size {
                    keep.extend(front);
                } else {
                    let dist = crowding(&self.pop, &front);
                    let mut order: Vec<usize> = (0..front.len()).collect();
                    order.sort_by(|&a, &b| dist[b].total_cmp(&dist[a]));
                    keep.extend(order.into_iter().take(self.size - keep.len()).map(|i| front[i]));
                    break;
                }
                if keep.len() == self.size {
                    break;
                }
            }
            keep.sort_unstable();
            self.pop = keep.into_iter().map(|i| self.pop[i].clone()).collect();
        }
        self.rank = vec![0; self.pop.len()];
        self.crowd = vec![0.0; self.pop.len()];
        for (r, front) in fronts(&self.pop).iter().enumerate() {
            let dist = crowding(&self.pop, front);
            for (&i, d) in front.iter().zip(dist) {
                self.rank[i] = r;
                self.crowd[i] = d;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ind(f: [f64; 2], violation: f64) -> Individual {
        Individual { x: vec![0.0], f, violation }
    }

    #[test]
    fn constrained_fronts() {
        let items = vec![
            ind([1.0, 4.0], 0.0),           // 0 front 0
            ind([2.0, 2.0], 0.0),           // 1 front 0
            ind([3.0, 3.0], 0.0),           // 2 dominated by 1
            ind([0.0, 0.0], 2.0),           // 3 infeasible, better objectives but feasible beats it
            ind([9.0, 9.0], 1.0),           // 4 infeasible, lower violation than 3
            ind([f64::NAN, 1.0], 0.0),      // 5 non-finite objective: worst
            ind([1.0, 1.0], f64::INFINITY), // 6 infinite violation
        ];
        let f = fronts(&items);
        assert_eq!(f[0], vec![0, 1]);
        assert_eq!(f[1], vec![2]);
        assert_eq!(f[2], vec![4]);
        assert_eq!(f[3], vec![3]);
        assert_eq!(f[4], vec![5, 6]);
        assert_eq!(f.iter().map(Vec::len).sum::<usize>(), items.len());
    }

    #[test]
    fn crowding_boundaries_and_interior() {
        let items = vec![ind([0.0, 3.0], 0.0), ind([1.0, 2.0], 0.0), ind([3.0, 0.0], 0.0), ind([2.0, 1.0], 0.0)];
        let front = vec![0, 1, 2, 3];
        let d = crowding(&items, &front);
        assert!(d[0].is_infinite() && d[2].is_infinite());
        // Member 1: f1 gap (2-0)/3, f2 gap (3-1)/3; member 3: (3-1)/3 and (2-0)/3.
        assert!((d[1] - 4.0 / 3.0).abs() < 1e-12 && (d[3] - 4.0 / 3.0).abs() < 1e-12);
        assert!(crowding(&items, &[1, 3]).iter().all(|v| v.is_infinite()));
    }

    fn zdt1(x: &[f64]) -> [f64; 2] {
        let g = 1.0 + 9.0 * x[1..].iter().sum::<f64>() / (x.len() - 1) as f64;
        [x[0], g * (1.0 - (x[0] / g).sqrt())]
    }

    #[test]
    fn zdt1_front() {
        let seed = 1;
        let mut ga = Nsga::new(6, 40, seed);
        let mut rng = Rng::new(5);
        let score = |x: Vec<f64>| Individual { f: zdt1(&x), x, violation: 0.0 };
        ga.set_population((0..40).map(|_| score((0..6).map(|_| rng.next_f64()).collect())).collect());
        for _ in 0..60 {
            let kids = ga.offspring();
            assert!(kids.len() == 40 && kids.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
            ga.select(kids.into_iter().map(score).collect());
            assert_eq!(ga.population().len(), 40);
        }
        let pop = ga.population();
        let front = &fronts(pop)[0];
        for &i in front {
            let [f1, f2] = pop[i].f;
            assert!((f2 - (1.0 - f1.sqrt())).abs() < 0.05, "off the front: {f1} {f2}");
        }
        let lo = front.iter().map(|&i| pop[i].f[0]).fold(f64::INFINITY, f64::min);
        let hi = front.iter().map(|&i| pop[i].f[0]).fold(f64::NEG_INFINITY, f64::max);
        assert!(lo < 0.05 && hi > 0.95, "span {lo}..{hi}");
    }

    #[test]
    fn same_seed_same_offspring() {
        let make = || {
            let mut ga = Nsga::new(3, 8, 2);
            ga.set_population((0..8).map(|i| Individual { x: vec![i as f64 / 8.0; 3], f: [i as f64, 8.0 - i as f64], violation: 0.0 }).collect());
            ga.offspring()
        };
        assert_eq!(make(), make());
    }
}
