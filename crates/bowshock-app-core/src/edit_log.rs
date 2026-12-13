//! The log line of an edit: its undo label and what it changed in the rocket, field by field, so a bug report's log can be replayed.

use bowshock_model::Rocket;
use serde_json::Value;

/// Changes listed per edit; the rest are counted.
const MAX_CHANGES: usize = 12;
/// Longest value printed (an added part's whole description is cut here).
const MAX_VALUE: usize = 160;

/// Logs edit `label` that took the rocket from `before` to `after`.
pub fn log_edit(label: &str, before: &Rocket, after: &Rocket) {
    if log::log_enabled!(target: "bowshock::edit", log::Level::Info) {
        log::info!(target: "bowshock::edit", "\"{label}\": {}", describe(before, after));
    }
}

/// What changed from `before` to `after`: `parts[2].kind.BodyTube.length: 0.3 → 0.35; …`, at most [`MAX_CHANGES`] of them.
pub fn describe(before: &Rocket, after: &Rocket) -> String {
    let (Ok(a), Ok(b)) = (serde_json::to_value(before), serde_json::to_value(after)) else {
        return "(not serialisable)".to_string();
    };
    let mut changes = Vec::new();
    diff(&mut String::new(), &a, &b, &mut changes);
    if changes.is_empty() {
        return "no stored change".to_string();
    }
    let more = changes.len().saturating_sub(MAX_CHANGES);
    changes.truncate(MAX_CHANGES);
    let mut out = changes.join("; ");
    if more > 0 {
        out.push_str(&format!("; and {more} more"));
    }
    out
}

fn diff(path: &mut String, a: &Value, b: &Value, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (key, va) in x {
                let len = path.len();
                push_key(path, key);
                match y.get(key) {
                    Some(vb) => diff(path, va, vb, out),
                    None => out.push(format!("{path} removed")),
                }
                path.truncate(len);
            }
            for (key, vb) in y.iter().filter(|(k, _)| !x.contains_key(*k)) {
                let len = path.len();
                push_key(path, key);
                out.push(format!("{path} = {}", short(vb)));
                path.truncate(len);
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            for (i, (va, vb)) in x.iter().zip(y).enumerate() {
                let len = path.len();
                path.push_str(&format!("[{i}]"));
                diff(path, va, vb, out);
                path.truncate(len);
            }
            for (i, v) in y.iter().enumerate().skip(x.len()) {
                out.push(format!("{path}[{i}] added: {}", short(v)));
            }
            for (i, v) in x.iter().enumerate().skip(y.len()) {
                out.push(format!("{path}[{i}] removed: {}", short(v)));
            }
        }
        _ if a != b => out.push(format!("{path}: {} → {}", short(a), short(b))),
        _ => {}
    }
}

fn push_key(path: &mut String, key: &str) {
    if !path.is_empty() {
        path.push('.');
    }
    path.push_str(key);
}

/// `v` on one line: numbers to 6 significant digits, anything long cut with `…`.
fn short(v: &Value) -> String {
    let text = match v {
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() => format!("{}", (f * 1e6).round() / 1e6),
            _ => n.to_string(),
        },
        other => other.to_string(),
    };
    match text.char_indices().nth(MAX_VALUE) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{NoseShape, PartKind};

    #[test]
    fn an_edit_reads_as_the_field_it_changed_and_its_values() {
        let mut before = Rocket::default();
        before.insert(0, PartKind::BodyTube { length: 0.3, diameter: 0.1 }).unwrap();
        let mut after = before.clone();
        let id = after.parts()[0].id;
        after.set_kind(id, PartKind::BodyTube { length: 0.35, diameter: 0.1 });
        let line = describe(&before, &after);
        assert!(line.contains("length: 0.3 → 0.35"), "{line}");
        assert!(!line.contains("diameter"), "{line}");

        let mut added = after.clone();
        added.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        assert!(describe(&after, &added).contains("added"), "{}", describe(&after, &added));
    }
}
