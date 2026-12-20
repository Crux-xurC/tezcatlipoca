//! activity.json, version 2: which events move which objects of a picture. Version 1 (tezcatl's activity_map) reads as
//! it is. What is new:
//!
//!   "match": {"decision": "pass", "port": [25, 465]}   beside "when": the event's row must have these values (a list: one of them)
//!   "set": {"glyph": "x"}   names a word; a later rule's fly / text writes it as {glyph} (a rule may have set, effects or both)
//!   "group": "glyph"        of the rules with one group only the first that matches is applied (citlalpol.json's way)
//!   {"type": "fly", "text": "..", "path": "leg-in" | ["leg-in", "leg-out", "-leg-in"], "period_ms": 1200, "stop": true}
//!                           a text that travels once along the paths (- : backwards) and is gone; stop: ends with a red x
//!   "max_flying": 6         more at once are counted, not drawn
//! Pure: what an effect looks like is the picture's (picture.rs).
use regex_lite::{Captures, Regex};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

type Object = Map<String, Value>;

const EFFECTS: [&str; 12] = ["color", "stroke", "glow", "pulse", "blink", "show", "hide", "text", "rotate", "travel", "reset", "fly"];

struct Rule {
    when: String,
    is: Object,
    group: Option<Value>,
    set: Object,
    effects: Vec<Object>,
}

pub struct Rules {
    pub image: String,
    pub problems: Vec<String>,
    pub max_flying: usize,
    rules: Vec<Rule>,
    word: Regex,
}

pub fn text(e: &Object, key: &str) -> Option<String> {
    match e.get(key) {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(v) => Some(v.to_string()),
    }
}

pub fn paths(e: &Object) -> Vec<String> {
    match e.get("path") {
        Some(Value::Array(a)) => a.iter().map(|p| p.as_str().unwrap_or("").to_string()).collect(),
        Some(Value::String(s)) => vec![s.clone()],
        _ => vec![],
    }
}

/// * stands for anything
fn fits(pattern: &str, s: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = s.strip_prefix(first) else { return false };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else { return rest.is_empty() };
    for p in parts {
        let Some(i) = rest.find(p) else { return false };
        rest = &rest[i + p.len()..];
    }
    rest.ends_with(last)
}

fn wrong(e: &Value, id: &Regex, colour: &Regex) -> Option<String> {
    let none = || Some(format!("no effect {e} ({})", EFFECTS.join(", ")));
    let Some(e) = e.as_object() else { return none() };
    let Some(t) = e.get("type").and_then(Value::as_str).filter(|t| EFFECTS.contains(t)) else { return none() };
    let is = |v: Option<&Value>, r: &Regex| v.and_then(Value::as_str).is_some_and(|s| r.is_match(s));
    let given = |k: &str| e.get(k).filter(|v| !v.is_null());
    if t != "fly" && !is(e.get("target"), id) {
        return Some("target must be an id of the picture".into());
    }
    if (t == "color" || t == "stroke") && !is(e.get("value"), colour) {
        return Some(format!("{t} needs value, a colour"));
    }
    if given("color").is_some() && !is(e.get("color"), colour) {
        return Some("color must be a colour".into());
    }
    if t == "text" && given("value").is_none() || t == "fly" && given("text").is_none_or(|v| v.as_str() == Some("")) {
        return Some(format!("{t} needs its text"));
    }
    if t == "travel" || t == "fly" {
        let ps = paths(e);
        if ps.is_empty() || !ps.iter().all(|p| id.is_match(p.trim_start_matches('-'))) {
            return Some(format!("{t} needs path: ids of paths"));
        }
    }
    for k in ["period_ms", "for_ms", "deg", "width"] {
        if given(k).is_some_and(|v| !v.is_number()) {
            return Some(format!("{k} must be a number"));
        }
    }
    given("period_ms").and_then(Value::as_f64).is_some_and(|n| n <= 0.0).then(|| "period_ms must be above 0".into())
}

impl Rules {
    pub fn new(doc: &Value) -> Result<Rules, String> {
        if !matches!(doc.get("version").and_then(Value::as_i64), Some(1 | 2)) {
            return Err(r#"activity.json: "version" must be 1 or 2"#.into());
        }
        let image = doc.get("image").and_then(Value::as_str).filter(|s| !s.is_empty());
        let image = image.ok_or(r#"activity.json: "image" must be a path to an SVG"#)?.to_string();
        let id = Regex::new(r"^[A-Za-z_][A-Za-z0-9_.:-]{0,127}$").unwrap();
        let colour = Regex::new(r"^(#[0-9a-fA-F]{3,8}|[a-zA-Z]{3,20}|(rgb|hsl)a?\([0-9.,%\s]+\))$").unwrap();
        let (mut problems, mut rules) = (vec![], vec![]);
        for (n, r) in doc.get("rules").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let Some(when) = r.get("when").and_then(Value::as_str) else {
                problems.push(format!("rule {}: when must be a pattern", n + 1));
                continue;
            };
            let object = |k: &str| match r.get(k) {
                None | Some(Value::Null) => Ok(Map::new()),
                Some(Value::Object(o)) => Ok(o.clone()),
                _ => Err(format!("{k} must be an object")),
            };
            let made = object("set").and_then(|set| {
                let effects = r.get("effects").and_then(Value::as_array).cloned().unwrap_or_default();
                if effects.is_empty() && set.is_empty() {
                    return Err("no effects".into());
                }
                if let Some(why) = effects.iter().find_map(|e| wrong(e, &id, &colour)) {
                    return Err(why);
                }
                let effects = effects.into_iter().filter_map(|e| if let Value::Object(o) = e { Some(o) } else { None }).collect();
                let group = r.get("group").filter(|g| !g.is_null()).cloned();
                Ok(Rule { when: when.to_string(), is: object("match")?, group, set, effects })
            });
            match made {
                Ok(rule) => rules.push(rule),
                Err(why) => problems.push(format!("rule {} ({when}): {why}", n + 1)),
            }
        }
        let max_flying = doc.get("max_flying").and_then(Value::as_u64).unwrap_or(6) as usize;
        Ok(Rules { image, problems, max_flying, rules, word: Regex::new(r"\{(\w+)\}").unwrap() })
    }

    /// the effects of an event {address, row}, in the order written
    pub fn effects(&self, event: &Value) -> Vec<Object> {
        let Some(address) = event.get("address").and_then(Value::as_str) else { return vec![] };
        let row = event.get("row").and_then(Value::as_object);
        let same = |have: &Value, want: &Value| have == want || (have.is_number() && want.is_number() && have.as_f64() == want.as_f64());
        let (mut seen, mut words, mut out): (Vec<&Value>, Object, Vec<Object>) = (vec![], Map::new(), vec![]);
        for r in &self.rules {
            if r.group.as_ref().is_some_and(|g| seen.contains(&g)) || !fits(&r.when, address) {
                continue;
            }
            let has = |(k, v): (&String, &Value)| {
                let have = row.and_then(|r| r.get(k)).unwrap_or(&Value::Null);
                v.as_array().map_or_else(|| same(have, v), |a| a.iter().any(|w| same(have, w)))
            };
            if !r.is.iter().all(has) {
                continue;
            }
            words.extend(r.set.clone());
            out.extend(r.effects.iter().map(|e| self.filled(e, &words)));
            seen.extend(r.group.as_ref());
        }
        out
    }

    fn filled(&self, e: &Object, words: &Object) -> Object {
        let key = match e["type"].as_str() {
            Some("fly") => "text",
            Some("text") => "value",
            _ => return e.clone(),
        };
        let mut e = e.clone();
        if let Some(s) = text(&e, key).filter(|s| s.contains('{')) {
            let s = self.word.replace_all(&s, |c: &Captures| text(words, &c[1]).unwrap_or_else(|| c[0].to_string())).into_owned();
            e.insert(key.into(), s.into());
        }
        e
    }

    pub fn ids(&self) -> BTreeSet<String> {
        let all = self.rules.iter().flat_map(|r| &r.effects);
        all.flat_map(|e| paths(e).iter().map(|p| p.trim_start_matches('-').to_string()).chain(text(e, "target")).collect::<Vec<_>>()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn citlalpol() {
        let r = Rules::new(&serde_json::from_str(include_str!("../../scenes/citlalpol/activity.json")).unwrap()).unwrap();
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        let fly = |row: Value| -> Vec<(String, Vec<String>)> {
            let address = format!("record:citlalpol/{}", row["decision"].as_str().unwrap());
            let es = r.effects(&json!({"address": address, "row": row}));
            es.iter().filter(|e| e["type"] == "fly").map(|e| (text(e, "text").unwrap(), paths(e))).collect()
        };
        assert_eq!(fly(json!({"decision": "pass", "proto": "connect", "port": 443})), [("🛜".into(), vec!["leg-in".into(), "leg-out".into()])]);
        assert_eq!(fly(json!({"decision": "refuse", "proto": "tcp", "port": 22})), [("⌨️".into(), vec!["leg-in".into()])]);
        for i in r.ids() {
            assert!(include_str!("../../scenes/citlalpol/scene.svg").contains(&format!("id=\"{i}\"")), "{i}");
        }
    }

    #[test]
    fn version_1() {
        let r = Rules::new(&json!({"version": 1, "image": "a.svg", "rules": [
            {"when": "running:x/*", "effects": [{"target": "e", "type": "pulse"}]},
            {"when": "a.b", "effects": [{"target": "e", "type": "nope"}]}, {"when": "c"}, 3]})).unwrap();
        assert_eq!(r.effects(&json!({"address": "running:x/a/b"})).len(), 1);
        assert!(r.effects(&json!({"address": "running:xx"})).is_empty());
        assert_eq!(r.problems.len(), 3);
        assert!(Rules::new(&json!({"version": 3, "image": "a"})).is_err());
    }

    #[test]
    fn patterns() {
        for (p, s, want) in [("a*", "a", true), ("*", "", true), ("a", "ab", false), ("a*b*c", "axbxc", true), ("a*b", "aXbX", false), ("ab*ba", "aba", false), ("*b*", "abc", true)] {
            assert_eq!(fits(p, s), want, "{p} {s}");
        }
    }
}
