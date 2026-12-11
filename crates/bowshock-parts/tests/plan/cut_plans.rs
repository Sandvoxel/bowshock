//! Cut plans for tube stock.

use super::*;

/// The cut plan of each 3.0"-bore body tube product family for `pieces`, with its family key.
fn family_plans(catalog: &Catalog, pieces: &[f64]) -> Vec<(String, Option<cutting::CutPlan>)> {
    let rows = catalog.by_category(Category::BodyTube).filter(|p| p.dims.id_m.is_some_and(|i| (i - 0.0762).abs() <= 0.0002));
    families(rows)
        .into_iter()
        .map(|(key, rows)| {
            let stocks: Vec<(f64, f64)> = rows.iter().map(|p| (p.dims.length_m.unwrap(), p.price_usd.unwrap())).collect();
            (key, cutting::cut(pieces, &stocks, KERF))
        })
        .collect()
}

fn cheapest(plans: &[(String, Option<cutting::CutPlan>)]) -> (&str, &cutting::CutPlan) {
    plans.iter().filter_map(|(k, p)| p.as_ref().map(|p| (k.as_str(), p))).min_by(|a, b| a.1.total.total_cmp(&b.1.total)).unwrap()
}

#[test]
fn two_36_inch_pieces_buy_loc_phenolic() {
    let catalog = catalog();
    let plans = family_plans(&catalog, &[0.9144, 0.9144]);
    let (key, plan) = cheapest(&plans);
    let loc = row(&catalog, "loc", "Phenolic Airframe Tubing", None);
    assert_eq!(key, loc.product_key());
    assert!((plan.total - 51.58).abs() < 1e-9, "{}", plan.total);
    assert_eq!(plan.bought.len(), 2);
    assert!(plan.bought.iter().all(|b| b.0 == 0.9144 && b.2 == vec![0.9144]));
    assert!(!plan.approximate);
    // The 34" cardboard cannot hold a 36" piece.
    let cardboard = row(&catalog, "loc", "Cardboard Airframes", None);
    assert!(plans.iter().find(|(k, _)| k == cardboard.product_key()).unwrap().1.is_none());
}

#[test]
fn shortened_pieces_buy_cardboard() {
    let catalog = catalog();
    let plans = family_plans(&catalog, &[0.8636, 0.8636]);
    let (key, plan) = cheapest(&plans);
    assert_eq!(key, row(&catalog, "loc", "Cardboard Airframes", None).product_key());
    assert!((plan.total - 28.32).abs() < 1e-9, "{}", plan.total);
    assert_eq!(plan.bought.len(), 2);
}

#[test]
fn families_group_variants_of_one_product() {
    let catalog = catalog();
    let all = families(catalog.by_category(Category::BodyTube));
    let wildman = row(&catalog, "wildman", "G12-3.0", Some("30")).product_key().to_string();
    assert_eq!(all[&wildman].len(), 2);
    assert!(all.values().all(|rows| rows.iter().all(|p| p.product_key() == rows[0].product_key())));
}

#[test]
fn kerf_rule() {
    // A piece as long as the stock fits; two pieces need one kerf between them.
    let one = cutting::cut(&[0.9144], &[(0.9144, 10.0)], KERF).unwrap();
    assert_eq!((one.bought.len(), one.total), (1, 10.0));
    let two = cutting::cut(&[0.4485, 0.4485], &[(0.9, 10.0)], KERF).unwrap();
    assert_eq!(two.bought.len(), 1);
    let apart = cutting::cut(&[0.4486, 0.4486], &[(0.9, 10.0)], KERF).unwrap();
    assert_eq!(apart.bought.len(), 2);
    assert!(cutting::cut(&[0.91], &[(0.9, 10.0)], KERF).is_none());
    let none = cutting::cut(&[], &[(0.9, 10.0)], KERF).unwrap();
    assert_eq!((none.bought.len(), none.total), (0, 0.0));
}

#[test]
fn mixed_lengths_take_the_cheapest_mix() {
    // 0.9 needs the long stock; 0.45 fits the short one: 10 + 6 beats 2 × 10.
    let plan = cutting::cut(&[0.45, 0.9], &[(1.0, 10.0), (0.5, 6.0)], KERF).unwrap();
    assert_eq!(plan.total, 16.0);
    assert!((plan.waste - (1.5 - 1.35)).abs() < 1e-9);
}

/// The cheapest price by trying every assignment of pieces to bins and stock types.
fn brute(pieces: &[f64], stocks: &[(f64, f64)], bins: &mut Vec<(usize, f64)>, i: usize) -> f64 {
    if i == pieces.len() {
        return bins.iter().map(|b| stocks[b.0].1).sum();
    }
    let p = pieces[i];
    let mut best = f64::INFINITY;
    for b in 0..bins.len() {
        let (s, load) = bins[b];
        if load + p + KERF <= stocks[s].0 + KERF + 1e-9 {
            bins[b].1 += p + KERF;
            best = best.min(brute(pieces, stocks, bins, i + 1));
            bins[b].1 -= p + KERF;
        }
    }
    for s in 0..stocks.len() {
        if p <= stocks[s].0 + 1e-9 {
            bins.push((s, p + KERF));
            best = best.min(brute(pieces, stocks, bins, i + 1));
            bins.pop();
        }
    }
    best
}

#[test]
fn exact_search_matches_brute_force() {
    let mut seed = 12345u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / f64::from(1u32 << 31)
    };
    for _ in 0..60 {
        let n = 2 + (next() * 5.0) as usize;
        let pieces: Vec<f64> = (0..n).map(|_| 0.1 + next() * 0.7).collect();
        let stocks: Vec<(f64, f64)> = (0..3).map(|_| (0.8 + next() * 1.2, 5.0 + (next() * 20.0).round())).collect();
        let mut sorted = pieces.clone();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let want = brute(&sorted, &stocks, &mut Vec::new(), 0);
        let plan = cutting::cut(&pieces, &stocks, KERF).unwrap();
        assert!((plan.total - want).abs() < 1e-9, "{pieces:?} {stocks:?}: {} vs {want}", plan.total);
        let mut cut: Vec<f64> = plan.bought.iter().flat_map(|b| b.2.clone()).collect();
        cut.sort_by(|a, b| b.total_cmp(a));
        assert_eq!(cut, sorted);
        for (len, _, held) in &plan.bought {
            assert!(held.iter().sum::<f64>() + KERF * (held.len() - 1) as f64 <= len + 1e-9);
        }
        assert!(!plan.approximate);
    }
}

#[test]
fn many_pieces_are_approximate() {
    let pieces = vec![0.1; 13];
    let plan = cutting::cut(&pieces, &[(1.0, 5.0)], KERF).unwrap();
    assert!(plan.approximate);
    assert_eq!(plan.bought.iter().map(|b| b.2.len()).sum::<usize>(), 13);
    assert_eq!(plan.total, 10.0);
    for (len, _, held) in &plan.bought {
        assert!(held.iter().sum::<f64>() + KERF * (held.len() - 1) as f64 <= len + 1e-9);
    }
    assert!(!cutting::cut(&pieces[..12], &[(1.0, 5.0)], KERF).unwrap().approximate);
}
