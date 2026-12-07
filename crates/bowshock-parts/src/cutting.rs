//! Cut plans for tube stock: which stock lengths to buy and which pieces to saw from each.

use std::collections::BTreeMap;

use crate::catalog::CatalogPart;

/// Saw kerf between pieces, m.
pub const KERF: f64 = 0.003;

/// Most pieces the exact search handles; more get the first-fit-decreasing fallback.
pub const EXACT_LIMIT: usize = 12;

/// Slack for float comparisons of lengths and prices.
const EPS: f64 = 1e-9;

/// Search nodes after which the exact search gives up and keeps its best plan so far.
const NODE_BUDGET: u64 = 3_000_000;

/// What to buy and how to cut it.
#[derive(Clone, Debug, PartialEq)]
pub struct CutPlan {
    /// Each bought stock piece: (stock length, price, the pieces cut from it).
    pub bought: Vec<(f64, f64, Vec<f64>)>,
    /// Total price.
    pub total: f64,
    /// Stock length left over, m.
    pub waste: f64,
    /// Whether the plan came from the first-fit-decreasing fallback (more than 12 pieces), not the exact search.
    pub approximate: bool,
}

/// The rows of every vendor product, one stock set per product: all options of one product (`CatalogPart::product_key`, so the
/// lengths a vendor sells one tube in) are interchangeable stock for a cut plan.
pub fn families<'c>(rows: impl Iterator<Item = &'c CatalogPart>) -> BTreeMap<String, Vec<&'c CatalogPart>> {
    let mut out: BTreeMap<String, Vec<&CatalogPart>> = BTreeMap::new();
    for row in rows {
        out.entry(row.product_key().to_string()).or_default().push(row);
    }
    out
}

/// One bought stock piece while searching.
#[derive(Clone)]
struct Bin {
    stock: usize,
    /// Sum of (piece + kerf) over its pieces, so the capacity is `length + kerf` and `n` pieces cost `n - 1` kerfs.
    load: f64,
    pieces: Vec<f64>,
}

/// The cheapest way to cut `pieces` (m) from stock lengths `stocks` (length m, price). A stock piece holds pieces whose sum
/// plus `kerf` between adjacent pieces is at most its length. `None` when a piece is longer than every stock length.
///
/// Up to [`EXACT_LIMIT`] pieces the plan is the exact minimum of price, then waste. More pieces use first-fit decreasing and
/// the plan is marked [`CutPlan::approximate`].
pub fn cut(pieces: &[f64], stocks: &[(f64, f64)], kerf: f64) -> Option<CutPlan> {
    let mut sorted: Vec<f64> = pieces.iter().copied().filter(|p| *p > 0.0).collect();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let stocks = undominated(stocks);
    let longest = stocks.iter().map(|s| s.0).fold(0.0, f64::max);
    if sorted.first().is_some_and(|p| *p > longest + EPS) {
        return None;
    }
    if sorted.is_empty() {
        return Some(CutPlan { bought: Vec::new(), total: 0.0, waste: 0.0, approximate: false });
    }
    let piece_sum: f64 = sorted.iter().sum();
    let ffd = [Pick::Cheapest, Pick::PerLength]
        .into_iter()
        .filter_map(|pick| first_fit(&sorted, &stocks, kerf, pick))
        .min_by(|a, b| key(a, &stocks).partial_cmp(&key(b, &stocks)).unwrap_or(std::cmp::Ordering::Equal))?;
    if sorted.len() > EXACT_LIMIT {
        return Some(plan(ffd, &stocks, piece_sum, true));
    }
    let (best, exhausted) = Search::new(&sorted, &stocks, kerf, ffd).run();
    Some(plan(best, &stocks, piece_sum, exhausted))
}

/// Drops stock options that another is at least as long and at least as cheap as.
fn undominated(stocks: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let usable: Vec<(f64, f64)> = stocks.iter().copied().filter(|s| s.0 > 0.0 && s.1.is_finite()).collect();
    usable
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            !usable.iter().enumerate().any(|(j, t)| {
                let covers = t.0 >= s.0 - EPS && t.1 <= s.1 + EPS;
                let same = (t.0 - s.0).abs() <= EPS && (t.1 - s.1).abs() <= EPS;
                covers && (!same || j < *i)
            })
        })
        .map(|(_, s)| *s)
        .collect()
}

/// (price, stock length) of a plan, the order plans compare in.
fn key(bins: &[Bin], stocks: &[(f64, f64)]) -> (f64, f64) {
    (bins.iter().map(|b| stocks[b.stock].1).sum(), bins.iter().map(|b| stocks[b.stock].0).sum())
}

fn plan(bins: Vec<Bin>, stocks: &[(f64, f64)], piece_sum: f64, approximate: bool) -> CutPlan {
    let mut bought: Vec<(f64, f64, Vec<f64>)> = bins.into_iter().map(|b| (stocks[b.stock].0, stocks[b.stock].1, b.pieces)).collect();
    bought.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.total_cmp(&a.1)));
    let total = bought.iter().map(|b| b.1).sum();
    let waste = bought.iter().map(|b| b.0).sum::<f64>() - piece_sum;
    CutPlan { bought, total, waste: waste.max(0.0), approximate }
}

/// Which stock a first-fit pass buys when no open bin has room.
#[derive(Clone, Copy)]
enum Pick {
    /// The cheapest stock that holds the piece.
    Cheapest,
    /// The lowest price per length among the stocks that hold the piece.
    PerLength,
}

/// First-fit decreasing: each piece into the first bin with room, else a new bin.
fn first_fit(pieces: &[f64], stocks: &[(f64, f64)], kerf: f64, pick: Pick) -> Option<Vec<Bin>> {
    let mut bins: Vec<Bin> = Vec::new();
    for &p in pieces {
        if let Some(bin) = bins.iter_mut().find(|b| b.load + p + kerf <= stocks[b.stock].0 + kerf + EPS) {
            bin.load += p + kerf;
            bin.pieces.push(p);
            continue;
        }
        let fitting = stocks.iter().enumerate().filter(|(_, s)| p <= s.0 + EPS);
        let stock = match pick {
            Pick::Cheapest => fitting.min_by(|a, b| a.1 .1.total_cmp(&b.1 .1).then(b.1 .0.total_cmp(&a.1 .0))),
            Pick::PerLength => fitting.min_by(|a, b| (a.1 .1 / a.1 .0).total_cmp(&(b.1 .1 / b.1 .0)).then(a.1 .1.total_cmp(&b.1 .1))),
        }?
        .0;
        bins.push(Bin { stock, load: p + kerf, pieces: vec![p] });
    }
    Some(bins)
}

/// Branch and bound over assigning pieces (longest first) to open bins or to a newly bought stock piece of any length.
struct Search<'a> {
    pieces: &'a [f64],
    stocks: &'a [(f64, f64)],
    kerf: f64,
    /// `suffix[i]`: the load of pieces `i..`.
    suffix: Vec<f64>,
    /// Lowest price per length of any stock, the bound on what the remaining load costs.
    ratio: f64,
    bins: Vec<Bin>,
    best: Vec<Bin>,
    best_key: (f64, f64),
    nodes: u64,
    exhausted: bool,
}

impl<'a> Search<'a> {
    fn new(pieces: &'a [f64], stocks: &'a [(f64, f64)], kerf: f64, incumbent: Vec<Bin>) -> Self {
        let mut suffix = vec![0.0; pieces.len() + 1];
        for i in (0..pieces.len()).rev() {
            suffix[i] = suffix[i + 1] + pieces[i] + kerf;
        }
        let ratio = stocks.iter().map(|s| s.1 / (s.0 + kerf)).fold(f64::INFINITY, f64::min);
        let best_key = key(&incumbent, stocks);
        Search { pieces, stocks, kerf, suffix, ratio, bins: Vec::new(), best: incumbent, best_key, nodes: 0, exhausted: false }
    }

    /// The best plan and whether the node budget ran out before the search finished.
    fn run(mut self) -> (Vec<Bin>, bool) {
        self.dfs(0, 0.0, 0.0);
        (self.best, self.exhausted)
    }

    fn dfs(&mut self, i: usize, price: f64, length: f64) {
        if self.exhausted {
            return;
        }
        self.nodes += 1;
        if self.nodes > NODE_BUDGET {
            self.exhausted = true;
            return;
        }
        let (bp, bl) = self.best_key;
        if price > bp + EPS || (price >= bp - EPS && length >= bl - EPS) {
            return;
        }
        if i == self.pieces.len() {
            self.best = self.bins.clone();
            self.best_key = (price, length);
            return;
        }
        let free: f64 = self.bins.iter().map(|b| self.stocks[b.stock].0 + self.kerf - b.load).sum();
        let excess = self.suffix[i] - free;
        if excess > EPS && price + excess * self.ratio > bp + EPS {
            return;
        }
        let p = self.pieces[i];
        // Into an open bin (skipping bins in the same state as an earlier one).
        for b in 0..self.bins.len() {
            let (stock, load) = (self.bins[b].stock, self.bins[b].load);
            if load + p + self.kerf > self.stocks[stock].0 + self.kerf + EPS {
                continue;
            }
            if self.bins[..b].iter().any(|o| o.stock == stock && (o.load - load).abs() <= EPS) {
                continue;
            }
            self.bins[b].load += p + self.kerf;
            self.bins[b].pieces.push(p);
            self.dfs(i + 1, price, length);
            self.bins[b].load -= p + self.kerf;
            self.bins[b].pieces.pop();
        }
        // Into a newly bought stock piece, cheapest first.
        let mut options: Vec<usize> = (0..self.stocks.len()).filter(|&s| p <= self.stocks[s].0 + EPS).collect();
        options.sort_by(|&a, &b| self.stocks[a].1.total_cmp(&self.stocks[b].1));
        for s in options {
            self.bins.push(Bin { stock: s, load: p + self.kerf, pieces: vec![p] });
            self.dfs(i + 1, price + self.stocks[s].1, length + self.stocks[s].0);
            self.bins.pop();
        }
    }
}
