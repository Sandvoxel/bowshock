//! `cargo xtask accuracy-tables [--check]`: rewrites the generated tables of `docs/accuracy.md`, the blocks between `<!-- table:ID -->` and
//! `<!-- /table -->`, from the scorecard page `docs/validation.md` (`cargo run --release -p bowshock-sim --example scorecard`). The prose of
//! `docs/accuracy.md` quotes numbers from these tables and is not rewritten: read it after a regeneration.

type Res<T> = Result<T, String>;

fn neg(s: &str) -> String {
    s.replace('-', "−")
}

/// The cells of one Markdown table row: split on unescaped `|`, trimmed, with the bold markers removed.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim().trim_matches('|');
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev = None;
    for ch in line.chars() {
        if ch == '|' && prev != Some('\\') {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
        prev = Some(ch);
    }
    out.push(cur);
    out.into_iter().map(|c| c.trim().replace('*', "")).collect()
}

fn cell(c: &[String], i: usize) -> Res<&str> {
    c.get(i).map(String::as_str).ok_or_else(|| format!("a table row has no column {i}: {c:?}"))
}

/// A table row of the page: starts with `| ` and is not the separator line.
fn is_row(l: &str) -> bool {
    l.starts_with("| ") && !l.contains("---")
}

fn after<'a>(text: &'a str, marker: &str) -> Res<&'a str> {
    text.split(marker).nth(1).ok_or_else(|| format!("docs/validation.md has no `{marker}`"))
}

/// A decimal text rounded to two places, halves away from zero (Python's `Decimal.quantize(Decimal('0.01'), ROUND_HALF_UP)`).
fn round2(s: &str) -> Res<String> {
    let bad = || format!("not a decimal number: {s:?}");
    let (neg, body) = match s.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if int.is_empty() && frac.is_empty() || !int.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
        return Err(bad());
    }
    let digit = |i: usize| frac.as_bytes().get(i).map_or(0, |b| u64::from(b - b'0'));
    let int: u64 = if int.is_empty() { 0 } else { int.parse().map_err(|_| bad())? };
    let mut v = int * 100 + digit(0) * 10 + digit(1);
    if digit(2) >= 5 {
        v += 1;
    }
    Ok(format!("{}{}.{:02}", if neg { "-" } else { "" }, v / 100, v % 100))
}

/// Rows of a parsed section in insertion order, later rows replacing earlier ones with the same key (a Python dict).
struct Rows(Vec<((String, String), Vec<String>)>);

impl Rows {
    fn parse(t: &str) -> Res<Rows> {
        let mut rows: Vec<((String, String), Vec<String>)> = Vec::new();
        for l in t.lines().filter(|l| is_row(l) && !l.contains("quantity")) {
            let c = cells(l);
            let band = cell(&c, 1)?;
            let band = if band.starts_with("all") { "all" } else { band.split(' ').next().unwrap_or("") };
            let key = (cell(&c, 0)?.to_string(), band.to_string());
            match rows.iter_mut().find(|(k, _)| *k == key) {
                Some(r) => r.1 = c,
                None => rows.push((key, c)),
            }
        }
        Ok(Rows(rows))
    }
    fn get(&self, k: &(String, String)) -> Option<&Vec<String>> {
        self.0.iter().find(|(kk, _)| kk == k).map(|(_, c)| c)
    }
}

fn bands(v: &str) -> Res<Vec<String>> {
    let sec = after(v, "### holdout")?.split("## Results by configuration").next().unwrap_or_default();
    let (hold, train) = sec.split_once("### training").ok_or("docs/validation.md has no `### training` after `### holdout`")?;
    let (h_rows, t_rows) = (Rows::parse(hold)?, Rows::parse(train)?);
    let mut out = vec![
        "| quantity | band (Mach) | holdout n | holdout mean % | holdout bias | training n | training mean % | training bias |".to_string(),
        "|---|---|---|---|---|---|---|---|".to_string(),
    ];
    let bm = [("subsonic", "< 0.8"), ("transonic", "0.8-1.2"), ("supersonic", "1.2-2.5"), ("high", "2.5-5"), ("all", "**all**")];
    let quantities =
        [("CNa", "CNα (/rad)"), ("Xcp_cal", "Xcp (cal from nose)"), ("CD0", "CD0 (total drag, with base)"), ("CA_nobase", "CA (axial force without base)")];
    for (key, label) in quantities {
        let mut first = true;
        for (b, bl) in bm {
            let q = h_rows.0.iter().chain(t_rows.0.iter()).map(|(k, _)| k).find(|(q, bb)| q.starts_with(key) && bb == b).map(|(q, _)| q.clone());
            let Some(q) = q else { continue };
            let k = (q, b.to_string());
            let (h, t) = (h_rows.get(&k), t_rows.get(&k));
            let g = |x: Option<&Vec<String>>, i: usize| x.map_or("-".to_string(), |x| x.get(i).cloned().unwrap_or_default());
            let (mut n, mut mean) = (g(h, 2), g(h, 6));
            if b == "all" {
                let extra = if key == "Xcp_cal" { format!(" ({} cal mean)", round2(&g(h, 3))?) } else { String::new() };
                n = format!("**{n}**");
                mean = format!("**{mean}**{extra}");
            }
            let lead = if first { format!("{label} ") } else { String::new() };
            out.push(format!("| {lead}| {bl} | {n} | {mean} | {} | {} | {} | {} |", neg(&g(h, 5)), g(t, 2), g(t, 6), neg(&g(t, 5))));
            first = false;
        }
    }
    let nose = |t: &str| -> Res<Vec<String>> {
        let l = t.lines().find(|l| l.contains("CD_nose") && l.contains("| all |")).ok_or("docs/validation.md has no CD_nose `all` row")?;
        Ok(cells(l))
    };
    let (h, t) = (nose(hold)?, nose(train)?);
    out.push(format!(
        "| nose pressure drag | all bands | {} | {} | {} | {} | {} | {} |",
        cell(&h, 2)?,
        cell(&h, 6)?,
        neg(cell(&h, 5)?),
        cell(&t, 2)?,
        cell(&t, 6)?,
        neg(cell(&t, 5)?)
    ));
    Ok(out)
}

struct Flight {
    rocket: String,
    error: f64,
    mass: String,
}

fn flights(v: &str) -> Res<Vec<Flight>> {
    let sec = after(v, "## Flight validation")?.split("Apogee error by split").next().unwrap_or_default();
    let (mut rows, mut mass) = (Vec::new(), None);
    for l in sec.lines() {
        if l.starts_with("| rocket |") {
            mass = cells(l).iter().position(|c| c == "mass");
        } else if is_row(l) {
            let c = cells(l);
            let mass = mass.ok_or("a flight row comes before the `| rocket |` header")?;
            let e = cell(&c, 7)?.replace(['%', '+'], "");
            let e = e.trim().to_string();
            let error = e.parse().map_err(|_| format!("not a number: {e:?}"))?;
            rows.push(Flight { rocket: cell(&c, 0)?.to_string(), error, mass: cell(&c, mass)?.to_string() });
        }
    }
    Ok(rows)
}

/// The rows of the table that follows the paragraph starting with `name`.
fn block(v: &str, name: &str) -> Res<Vec<Vec<String>>> {
    let i = v.find(name).ok_or_else(|| format!("docs/validation.md has no `{name}`"))?;
    let t = v[i..].split("\n\n").nth(1).ok_or("a table is missing")?;
    Ok(t.lines().filter(|l| is_row(l) && !l.starts_with("| split")).map(cells).collect())
}

fn apogee_bands(v: &str) -> Res<Vec<String>> {
    let mut out = vec!["| split | peak-Mach band | n | mean \\|error\\| | bias | worst |".to_string(), "|---|---|---|---|---|---|".to_string()];
    let mut prev: Option<String> = None;
    for c in block(v, "Apogee error by split and peak-Mach band")? {
        let (sp, band) = (cell(&c, 0)?, cell(&c, 1)?);
        if band.starts_with("all, at the design") {
            continue;
        }
        let lab = match band {
            "subsonic" | "transonic" | "supersonic" => band,
            "high" if sp == "holdout" => "high (> 2.5)",
            "high" => "high",
            "all" => "**all**",
            _ => return Err(format!("unknown peak-Mach band {band:?}")),
        };
        let (mut n, mut mean, mut bias) = (cell(&c, 2)?.to_string(), cell(&c, 3)?.to_string(), cell(&c, 4)?.to_string());
        if band == "all" {
            (n, mean, bias) = (format!("**{n}**"), format!("**{mean}**"), format!("**{bias}**"));
        }
        let lead = if prev.as_deref() != Some(sp) { format!("{sp} ") } else { String::new() };
        out.push(format!("| {lead}| {lab} | {n} | {mean} | {} | {} |", neg(&bias), cell(&c, 5)?));
        prev = Some(sp.to_string());
    }
    Ok(out)
}

fn apogee_mass(v: &str) -> Res<Vec<String>> {
    let rows = flights(v)?;
    let dw: Vec<&Flight> = rows.iter().filter(|r| r.mass == "dry weighed" && (r.rocket.contains("E190") || r.rocket.contains("Adventurer"))).collect();
    let sub = |k: &str| {
        let xs: Vec<f64> = dw.iter().filter(|r| r.rocket.contains(k)).map(|r| r.error).collect();
        xs.iter().sum::<f64>() / xs.len() as f64
    };
    let n_e = dw.iter().filter(|r| r.rocket.contains("E190")).count();
    let n_a = dw.iter().filter(|r| r.rocket.contains("Adventurer")).count();
    let mut out = vec!["| split | mass | n | mean \\|error\\| | bias | worst |".to_string(), "|---|---|---|---|---|---|".to_string()];
    for c in block(v, "Apogee error by where the flown mass comes from")? {
        let (sp, mass) = (cell(&c, 0)?, cell(&c, 1)?);
        if mass == "all" {
            continue;
        }
        let mut label = match mass {
            "launch weight" => "launch weight recorded for the flight".to_string(),
            "design file" => "design file".to_string(),
            "dry weighed" => format!(
                "**dry weighed** (the {} Harvey Mudd course flights: {n_e} E190 at {:+.1} %, {n_a} Adventurer at {:+.1} %)",
                dw.len(),
                sub("E190"),
                sub("Adventurer")
            ),
            _ => return Err(format!("unknown mass source {mass:?}")),
        };
        if mass == "design file" {
            label += if sp == "holdout" { " (`.ork` flights)" } else { " (Wildhorn)" };
        }
        if mass == "dry weighed" && sp == "holdout" {
            label = "dry weighed (Goblin 10)".to_string();
        }
        if mass == "launch weight" && sp == "training" {
            label = "launch weight recorded".to_string();
        }
        out.push(format!("| {sp} | {label} | {} | {} | {} | {} |", cell(&c, 2)?, cell(&c, 3)?, neg(cell(&c, 4)?), cell(&c, 5)?));
    }
    Ok(out)
}

fn coverage(v: &str) -> Res<Vec<String>> {
    let t = after(v, "**Apogee intervals against the measured flights**")?;
    let t = t.split_once("\n\n").ok_or("the coverage table is missing")?.1.split("\n\n").next().unwrap_or_default();
    let rows: Vec<Vec<String>> = t.lines().filter(|l| is_row(l) && !l.starts_with("| dispersion")).map(cells).collect();
    let first = rows.first().ok_or("the coverage table has no rows")?;
    let h = cell(first, 5)?;
    let n_hold = h
        .split("(n ")
        .nth(1)
        .and_then(|s| s.split(')').next())
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        .ok_or_else(|| format!("no `(n N)` in {h:?}"))?;
    let mut out = vec![format!("| dispersion | inside 68 % | inside 90 % | holdout (68 / 90 %, n {n_hold}) |"), "|---|---|---|---|".to_string()];
    for c in &rows {
        let hold = cell(c, 5)?.split(" (").next().unwrap_or_default();
        let lab = match cell(c, 0)? {
            "thrust + mass" => "thrust 3 % + dry mass 2 %",
            "+ scalar drag 5 %" => "+ scalar drag 5 %",
            "+ aero model form" => "+ aero model form",
            "+ aero model form, delivered impulse -2.7 %" => "+ aero model form, thrust centred 2.7 % below the certified impulse (the app)",
            other => return Err(format!("unknown dispersion row {other:?}")),
        };
        let (mut a, mut b) = (cell(c, 2)?.to_string(), cell(c, 3)?.to_string());
        if cell(c, 0)? == "+ aero model form" {
            (a, b) = (format!("**{a}**"), format!("**{b}**"));
        }
        out.push(format!("| {lab} | {a} | {b} | {hold} |"));
    }
    Ok(out)
}

/// `accuracy` with the content of every `<!-- table:ID -->` … `<!-- /table -->` block rewritten from the scorecard page `validation`.
pub fn rewrite(accuracy: &str, validation: &str) -> Res<String> {
    type Table = fn(&str) -> Res<Vec<String>>;
    let tables: [(&str, Table); 4] = [("bands", bands), ("apogee-bands", apogee_bands), ("apogee-mass", apogee_mass), ("coverage", coverage)];
    let mut text = accuracy.to_string();
    for (id, table) in tables {
        let open = format!("<!-- table:{id} -->\n");
        let close = "\n<!-- /table -->";
        let body = table(validation)?.join("\n");
        let (mut out, mut rest, mut found) = (String::new(), text.as_str(), false);
        while let Some(at) = rest.find(&open) {
            let start = at + open.len();
            let Some(len) = rest[start..].find(close) else { break };
            out.push_str(&rest[..start]);
            out.push_str(&body);
            rest = &rest[start + len..];
            found = true;
        }
        if !found {
            return Err(format!("marker table:{id} missing in docs/accuracy.md"));
        }
        out.push_str(rest);
        text = out;
    }
    Ok(text)
}

pub fn run(args: &[String]) -> Res<()> {
    let check = match args {
        [] => false,
        [a] if a == "--check" => true,
        _ => return Err(crate::USAGE.into()),
    };
    let root = crate::root();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"));
    let (old, validation) = (read("docs/accuracy.md")?, read("docs/validation.md")?);
    let new = rewrite(&old, &validation)?;
    if check {
        if new != old {
            return Err("docs/accuracy.md: a generated table is out of date; run `cargo xtask accuracy-tables`".into());
        }
        println!("docs/accuracy.md tables are current");
    } else {
        std::fs::write(root.join("docs/accuracy.md"), &new).map_err(|e| format!("docs/accuracy.md: {e}"))?;
        println!("{}", if new == old { "unchanged" } else { "updated" });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALIDATION: &str = "## Flight validation\n\n| rocket | a | b | c | d | e | f | apogee error | mass |\n|---|---|---|---|---|---|---|---|---|\n\
| E190 one | | | | | | | +3.0% | dry weighed |\n| Adventurer two | | | | | | | -1.0% | dry weighed |\n\nApogee error by split\n";

    #[test]
    fn decimals_round_half_away_from_zero() {
        assert_eq!(round2("0.125").unwrap(), "0.13");
        assert_eq!(round2("-0.125").unwrap(), "-0.13");
        assert_eq!(round2("1.2").unwrap(), "1.20");
        assert_eq!(round2("3").unwrap(), "3.00");
        assert!(round2("x").is_err());
    }

    #[test]
    fn cells_split_on_unescaped_bars_and_drop_bold() {
        assert_eq!(cells("| **a** | b \\| c | d |"), ["a", "b \\| c", "d"]);
    }

    #[test]
    fn flights_are_read_under_the_mass_column() {
        let f = flights(VALIDATION).unwrap();
        assert_eq!((f.len(), f[1].error, f[0].mass.as_str()), (2, -1.0, "dry weighed"));
    }

    #[test]
    fn a_page_without_the_marker_is_an_error_and_a_missing_source_is_named() {
        let err = rewrite("no markers here", VALIDATION).unwrap_err();
        assert!(err.contains("### holdout"), "{err}");
    }
}
