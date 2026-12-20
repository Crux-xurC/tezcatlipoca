//! The skin: which panels the window holds, where, and how large. tezcatl's frame, and its `skin ...` lines written the
//! same way: the window is divided into lines along the main axis (h: columns side by side, v: rows), each line into its
//! panels, by whole-number ratios. A place is the line, then the order in it, from 1.
//!
//! Pure: a command changes this object only; the window compares the panels before and after and draws. Saved as JSON:
//!   {"name": "x", "axis": "h", "ratio": [3, 2], "columns": [[{"id": "shell", "ratio": 1, ...the panel's own keys}], ...]}
use regex_lite::Regex;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub type Spec = Map<String, Value>;
pub type Res<T> = Result<T, String>;

const MAX_LINES: usize = 26;
const MAX_RATIO: i64 = 1000;
pub const GAP: i64 = 4;
pub const HELP: &str = "main 1,2 | sub 1,2 [line] | axis h/v | equal [-m/-s] | zoom [-m/-s] [n] | unzoom | add <panel> | \
add <line> [order] <panel> | add line [n] | del <panel> | del <line> <order> | del line [n] | switch ver a b [line] | \
switch hor a b | focus <panel> / <line> <order> / x / x - / y / y - | name <name> | save [name] | read <name> | list | \
window WxH/max/full/normal";

#[derive(Clone, Debug)]
pub struct Skin {
    pub name: String,
    pub axis: char,
    pub ratio: Vec<i64>,
    pub columns: Vec<Vec<Spec>>,
    /// the sizes before a zoom
    pub before: Option<(Vec<i64>, HashMap<String, i64>)>,
}

/// a border between two lines (None) or between two panels of a line, and the index before it
pub type Border = (Option<usize>, usize);

pub fn id(p: &Spec) -> &str {
    p.get("id").and_then(Value::as_str).unwrap_or("")
}

fn ratio(p: &Spec) -> i64 {
    p.get("ratio").and_then(Value::as_i64).unwrap_or(1)
}

fn set_ratio(p: &mut Spec, n: i64) {
    p.insert("ratio".into(), n.into());
}

fn number(word: &str, low: i64, high: i64, what: &str) -> Res<i64> {
    match word.parse::<i64>() {
        Ok(n) if (1..=4).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_digit()) && (low..=high).contains(&n) => Ok(n),
        _ => Err(format!("{what}: {low} to {high}, got {word}")),
    }
}

fn ratios(word: &str, count: usize, what: &str) -> Res<Vec<i64>> {
    let out = word.split(',').map(|w| number(w, 1, MAX_RATIO, "a ratio")).collect::<Res<Vec<_>>>()?;
    if out.len() != count {
        return Err(format!("{what} has {count}, {} ratios given", out.len()));
    }
    Ok(out)
}

/// -m, -s, and the other words
fn which<'a>(a: &[&'a str]) -> (bool, bool, Vec<&'a str>) {
    let (m, s) = (a.contains(&"-m"), a.contains(&"-s"));
    (m || !s, s || !m, a.iter().copied().filter(|w| *w != "-m" && *w != "-s").collect())
}

/// size cut by ratios with gaps between -> (start, length) each, the last to the very end
pub fn shares(size: i64, parts: &[i64], gap: i64) -> Vec<(i64, i64)> {
    let free = (size - gap * (parts.len() as i64 - 1)).max(0);
    let total: i64 = parts.iter().sum();
    let (mut at, mut used) = (0, 0);
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            used += p;
            let end = (free as f64 * used as f64 / total as f64).round_ties_even() as i64 + gap * i as i64;
            let out = (at, (end - at).max(0));
            at = end + gap;
            out
        })
        .collect()
}

impl Skin {
    pub fn empty() -> Skin {
        Skin { name: String::new(), axis: 'h', ratio: vec![1], columns: vec![vec![]], before: None }
    }

    pub fn new(doc: &Value) -> Res<Skin> {
        let cols = doc.get("columns").and_then(Value::as_array).filter(|c| !c.is_empty() && c.len() <= MAX_LINES);
        let cols = cols.ok_or("a skin has columns: [[panel, ...], ...]")?;
        let axis = match doc.get("axis").map(|a| a.as_str()) {
            None | Some(Some("h")) => 'h',
            Some(Some("v")) => 'v',
            _ => return Err("axis is h or v".into()),
        };
        let name = Regex::new("^[A-Za-z][A-Za-z0-9_-]*$").unwrap();
        let (mut columns, mut seen) = (vec![], vec![]);
        for col in cols {
            let mut line = vec![];
            for p in col.as_array().ok_or("a line is a list of panels")? {
                let spec = p.as_object().filter(|s| name.is_match(id(s)));
                let mut spec = spec.ok_or_else(|| format!("a panel has an id (letters, digits, _ -): {p}"))?.clone();
                if seen.contains(&id(&spec).to_string()) {
                    return Err(format!("the panel {} is there twice", id(&spec)));
                }
                seen.push(id(&spec).to_string());
                spec.entry("ratio").or_insert(1.into());
                line.push(spec);
            }
            columns.push(line);
        }
        let given = doc.get("ratio").and_then(Value::as_array).cloned().unwrap_or_else(|| vec![json!(1); columns.len()]);
        let all = given.iter().chain(columns.iter().flatten().map(|p| &p["ratio"]));
        for r in all {
            if !r.as_i64().is_some_and(|n| (1..=MAX_RATIO).contains(&n)) {
                return Err(format!("a ratio is a whole number, 1 to {MAX_RATIO}: {r}"));
            }
        }
        if given.len() != columns.len() {
            return Err(format!("ratio has {} numbers for {} columns", given.len(), columns.len()));
        }
        let name = doc.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        Ok(Skin { name, axis, ratio: given.iter().filter_map(Value::as_i64).collect(), columns, before: None })
    }

    pub fn doc(&self) -> Value {
        json!({"name": self.name, "axis": self.axis.to_string(), "ratio": self.ratio, "columns": self.columns})
    }

    pub fn panels(&self) -> impl Iterator<Item = &Spec> {
        self.columns.iter().flatten()
    }

    pub fn ids(&self) -> Vec<String> {
        self.panels().map(|p| id(p).to_string()).collect()
    }

    fn place(&self, ident: &str) -> Option<(usize, usize)> {
        self.columns.iter().enumerate().find_map(|(c, col)| col.iter().position(|p| id(p) == ident).map(|r| (c, r)))
    }

    fn at(&self, line: &str, order: &str) -> Res<(usize, usize)> {
        let c = number(line, 1, self.columns.len() as i64, "the line")? as usize - 1;
        if self.columns[c].is_empty() {
            return Err(format!("the line {} is empty", c + 1));
        }
        Ok((c, number(order, 1, self.columns[c].len() as i64, "the order in the line")? as usize - 1))
    }

    pub fn said(&self) -> String {
        let line = |c: &Vec<Spec>| match c.is_empty() {
            true => "(empty)".to_string(),
            false => c.iter().map(|p| format!("{}:{}", id(p), ratio(p))).collect::<Vec<_>>().join(" "),
        };
        let nums = self.ratio.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        format!("{} {} | {}", self.axis, nums, self.columns.iter().map(line).collect::<Vec<_>>().join(" | "))
    }

    fn sub(&self, c: usize) -> Vec<i64> {
        self.columns[c].iter().map(ratio).collect()
    }

    fn set_sub(&mut self, c: usize, values: &[i64]) {
        for (p, v) in self.columns[c].iter_mut().zip(values) {
            set_ratio(p, *v);
        }
    }

    /// where each panel is: (id, [x, y, width, height])
    pub fn rects(&self, w: i64, h: i64) -> Vec<(String, [i64; 4])> {
        let (size, other) = if self.axis == 'h' { (w, h) } else { (h, w) };
        let mut out = vec![];
        for ((at, len), (c, col)) in shares(size, &self.ratio, GAP).into_iter().zip(self.columns.iter().enumerate()) {
            for ((at2, len2), p) in shares(other, &self.sub(c), GAP).into_iter().zip(col) {
                out.push((id(p).to_string(), if self.axis == 'h' { [at, at2, len, len2] } else { [at2, at, len2, len] }));
            }
        }
        out
    }

    // -- the lines typed ------------------------------------------------------------------
    /// -> the panel to focus, if any
    pub fn command(&mut self, words: &[&str], here: Option<&str>, catalogue: &Spec) -> Res<Option<String>> {
        let Some((verb, a)) = words.split_first() else { return Ok(None) };
        if !["zoom", "unzoom", "focus", "name"].contains(verb) {
            self.before = None;
        }
        let here_s = here.unwrap_or("");
        let how = |s: &str| Err(format!("skin {s}"));
        match (*verb, a) {
            ("main", [word]) => self.ratio = ratios(word, self.columns.len(), "the skin's lines")?,
            ("main", _) => return how("main 1,2"),
            ("sub", [word, rest @ ..]) if rest.len() < 2 => {
                let c = self.line(rest.first(), here_s)?;
                let r = ratios(word, self.columns[c].len(), &format!("the line {}", c + 1))?;
                self.set_sub(c, &r);
            }
            ("sub", _) => return how("sub 1,2 [line]"),
            ("axis", ["h"]) => self.axis = 'h',
            ("axis", ["v"]) => self.axis = 'v',
            ("axis", _) => return how("axis h | v"),
            ("equal", a) => {
                let (main, sub, rest) = which(a);
                if !rest.is_empty() {
                    return how("equal [-m | -s]");
                }
                if main {
                    self.ratio.fill(1);
                }
                if sub {
                    let c = self.line_of(here_s);
                    self.set_sub(c, &vec![1; self.columns[c].len()]);
                }
            }
            ("zoom", a) => {
                let (main, sub, rest) = which(a);
                if rest.len() > 1 {
                    return how("zoom [-m | -s] [n]");
                }
                let times = rest.first().map_or(Ok(10), |w| number(w, 2, 100, "zoom"))?;
                let (c, r) = self.place(here_s).ok_or("no panel to zoom")?;
                self.restore();
                self.before = Some((self.ratio.clone(), self.panels().map(|p| (id(p).to_string(), ratio(p))).collect()));
                let one = |n: usize, at: usize| (0..n).map(|i| if i == at { times } else { 1 }).collect::<Vec<_>>();
                if main && self.ratio.len() > 1 {
                    self.ratio = one(self.ratio.len(), c);
                }
                if sub {
                    self.set_sub(c, &one(self.columns[c].len(), r));
                }
            }
            ("unzoom", []) if self.before.is_some() => self.restore(),
            ("unzoom", []) => return Err("nothing is zoomed".into()),
            ("add", ["line", rest @ ..]) if rest.len() < 2 => {
                let n = self.columns.len() as i64 + 1;
                let n = rest.first().map_or(Ok(n), |w| number(w, 1, n, "the line"))? as usize;
                if self.columns.len() >= MAX_LINES {
                    return Err(format!("no more than {MAX_LINES} lines"));
                }
                self.columns.insert(n - 1, vec![]);
                self.ratio.insert(n - 1, 1);
            }
            ("add", [place @ .., kind]) if place.len() < 3 => return self.add(place, kind, here_s, catalogue).map(Some),
            ("add", _) => return how("add [line [order]] <panel>"),
            ("del", ["line", rest @ ..]) if rest.len() < 2 => {
                let n = self.columns.len() as i64;
                let n = rest.first().map_or(Ok(n), |w| number(w, 1, n, "the line"))? as usize;
                if !self.columns[n - 1].is_empty() {
                    return Err(format!("the line {n} has panels"));
                }
                if self.columns.len() == 1 {
                    return Err("the only line stays".into());
                }
                self.columns.remove(n - 1);
                self.ratio.remove(n - 1);
            }
            ("del", [_] | [_, _]) => {
                let (c, r) = self.named(a)?;
                let order = self.ids();
                let gone = self.columns[c].remove(r);
                if here == Some(id(&gone)) {
                    let i = order.iter().position(|x| x == id(&gone)).unwrap();
                    return Ok(order.get(i + 1).or_else(|| order.get(i.wrapping_sub(1))).cloned());
                }
            }
            ("del", _) => return how("del <panel> | <line> <order> | line [n]"),
            ("switch", ["ver", x, y, rest @ ..]) if rest.len() < 2 => {
                let c = self.line(rest.first(), here_s)?;
                let n = self.columns[c].len() as i64;
                let (x, y) = (number(x, 1, n, "the order in the line")?, number(y, 1, n, "the order in the line")?);
                self.columns[c].swap(x as usize - 1, y as usize - 1);
            }
            ("switch", ["hor", x, y]) => {
                let n = self.columns.len() as i64;
                let (x, y) = (number(x, 1, n, "the line")? as usize - 1, number(y, 1, n, "the line")? as usize - 1);
                self.columns.swap(x, y);
                self.ratio.swap(x, y);
            }
            ("switch", _) => return how("switch ver a b [line] | hor a b"),
            ("focus", [axis @ ("x" | "y")]) => return Ok(self.go(here_s, axis, 1)),
            ("focus", [axis @ ("x" | "y"), "-"]) => return Ok(self.go(here_s, axis, -1)),
            ("focus", [_] | [_, _]) => {
                let (c, r) = self.named(a)?;
                return Ok(Some(id(&self.columns[c][r]).to_string()));
            }
            ("focus", _) => return how("focus <panel> | <line> <order> | x | x - | y | y -"),
            ("name", [name]) => self.name = name.to_string(),
            _ => return Err(format!("no skin {} (skin {HELP})", words.join(" "))),
        }
        Ok(None)
    }

    fn line_of(&self, here: &str) -> usize {
        self.place(here).map_or(0, |p| p.0)
    }

    fn line(&self, word: Option<&&str>, here: &str) -> Res<usize> {
        match word {
            Some(w) => Ok(number(w, 1, self.columns.len() as i64, "the line")? as usize - 1),
            None => Ok(self.line_of(here)),
        }
    }

    /// <panel> or <line> <order>
    fn named(&self, a: &[&str]) -> Res<(usize, usize)> {
        match a {
            [line, order] => self.at(line, order),
            _ => self.place(a[0]).ok_or_else(|| format!("no panel {} ({})", a[0], self.ids().join(", "))),
        }
    }

    pub fn restore(&mut self) {
        if let Some((main, subs)) = self.before.take() {
            self.ratio = main;
            for p in self.columns.iter_mut().flatten() {
                if let Some(n) = subs.get(id(p)) {
                    set_ratio(p, *n);
                }
            }
        }
    }

    fn add(&mut self, place: &[&str], kind: &str, here: &str, catalogue: &Spec) -> Res<String> {
        let Some(Value::Object(spec)) = catalogue.get(kind) else {
            let mut all: Vec<_> = catalogue.keys().cloned().collect();
            all.sort();
            return Err(format!("no panel {kind} ({})", all.join(", ")));
        };
        let (mut spec, ids) = (spec.clone(), self.ids());
        if spec.shift_remove("once") == Some(Value::Bool(true)) && ids.iter().any(|i| i == kind) {
            return Err(format!("{kind} is there, and there is only one"));
        }
        let ident = std::iter::once(kind.to_string()).chain((2..).map(|n| format!("{kind}{n}"))).find(|i| !ids.contains(i)).unwrap();
        let c = match place.first() {
            Some(w) => number(w, 1, self.columns.len() as i64, "the line (skin add line makes one)")? as usize - 1,
            None => self.line_of(here),
        };
        let n = self.columns[c].len();
        let r = place.get(1).map_or(Ok(n as i64 + 1), |w| number(w, 1, n as i64 + 1, "the order in the line"))? as usize - 1;
        let sum: i64 = self.sub(c).iter().sum();
        let share = if n == 0 { 1 } else { (sum as f64 / n as f64).round_ties_even() as i64 };
        spec.insert("id".into(), ident.clone().into());
        set_ratio(&mut spec, share.clamp(1, MAX_RATIO));
        self.columns[c].insert(r, spec);
        Ok(ident)
    }

    fn go(&self, here: &str, axis: &str, step: i64) -> Option<String> {
        let Some((c, r)) = self.place(here) else { return self.ids().first().cloned() };
        let named = |c: usize, r: i64| Some(id(&self.columns[c][r.clamp(0, self.columns[c].len() as i64 - 1) as usize]).to_string());
        if (axis == "x") != (self.axis == 'h') {
            return named(c, r as i64 + step);
        }
        let mut c = c as i64 + step;
        while let Some(col) = usize::try_from(c).ok().and_then(|c| self.columns.get(c)) {
            if !col.is_empty() {
                return named(c as usize, r as i64);
            }
            c += step;
        }
        Some(here.to_string())
    }

    // -- the mouse ----------------------------------------------------------------------------
    pub fn border(&self, x: f64, y: f64, w: i64, h: i64) -> Option<Border> {
        let ((main, sub), (size, other)) = if self.axis == 'h' { ((x, y), (w, h)) } else { ((y, x), (h, w)) };
        let hit = |parts: &[(i64, i64)], v: f64| {
            let slack = 3.0;
            parts[..parts.len().max(1) - 1].iter().position(|(at, n)| ((at + n) as f64 - slack..=(at + n + GAP) as f64 + slack).contains(&v))
        };
        let lines = shares(size, &self.ratio, GAP);
        if let Some(i) = hit(&lines, main) {
            return Some((None, i));
        }
        let c = lines.iter().position(|(at, n)| (*at as f64..=(at + n) as f64).contains(&main))?;
        if self.columns[c].is_empty() {
            return None;
        }
        hit(&shares(other, &self.sub(c), GAP), sub).map(|i| (Some(c), i))
    }

    /// the ratios a border is between
    pub fn beside(&self, b: Border) -> Vec<i64> {
        b.0.map_or_else(|| self.ratio.clone(), |c| self.sub(c))
    }

    /// is there still such a border, between as many
    pub fn beside_is(&self, b: Border, count: usize) -> bool {
        b.0.is_none_or(|c| c < self.columns.len()) && self.beside(b).len() == count
    }

    /// start: the ratios when the border was taken; by: pixels moved since -> the ratios now, in hundredths
    pub fn drag(&mut self, (c, i): Border, start: &[i64], by: i64, size: i64) {
        let mut n: Vec<i64> = shares(size, start, GAP).iter().map(|p| p.1).collect();
        let by = by.min(n[i + 1] - 20).max(20 - n[i]);
        n[i] += by;
        n[i + 1] -= by;
        let total = n.iter().sum::<i64>().max(1) as f64;
        let now: Vec<i64> = n.iter().map(|x| ((100 * x) as f64 / total).round_ties_even().max(1.0) as i64).collect();
        self.before = None;
        match c {
            None => self.ratio = now,
            Some(c) if c < self.columns.len() => self.set_sub(c, &now),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin() -> Skin {
        Skin::new(&serde_json::from_str(include_str!("../../layouts/default.json")).unwrap()).unwrap()
    }

    fn run(s: &mut Skin, line: &str, here: &str) -> Res<Option<String>> {
        let cat = json!({"shell": {}, "edit": {"cmd": ["kak"], "once": true}});
        s.command(&line.split_whitespace().collect::<Vec<_>>(), Some(here), cat.as_object().unwrap())
    }

    #[test]
    fn sizes() {
        let mut s = skin();
        let mut said = |line: &str, here: &str| run(&mut s, line, here).map(|_| s.said()).unwrap();
        said("main 1,4", "edit");
        assert_eq!(said("sub 5,1 2", "edit"), "h 1,4 | edit:3 shell:2 | picture:5 table:1");
        assert_eq!(said("zoom", "edit"), "h 10,1 | edit:10 shell:1 | picture:5 table:1");
        assert_eq!(said("zoom 5", "table"), "h 1,5 | edit:3 shell:2 | picture:1 table:5");
        assert_eq!(said("unzoom", "edit"), "h 1,4 | edit:3 shell:2 | picture:5 table:1");
        assert_eq!(said("equal -s", "edit"), "h 1,4 | edit:1 shell:1 | picture:5 table:1");
        for bad in ["main 1", "main 0,1", "main a,b", "sub 1,2 9", "zoom 1", "unzoom", "nope", "add", "switch ver 1 9", "del", "focus", "add line x", "sub"] {
            assert!(run(&mut s, bad, "edit").is_err(), "{bad}");
        }
    }

    #[test]
    fn places() {
        let mut s = skin();
        let is = |v: Res<Option<String>>, want: &str| assert_eq!(v.unwrap().as_deref(), Some(want));
        is(run(&mut s, "add 2 1 shell", "edit"), "shell2");
        is(run(&mut s, "add shell", "edit"), "shell3");
        assert_eq!(s.ids(), ["edit", "shell", "shell3", "shell2", "picture", "table"]);
        assert!(run(&mut s, "add edit", "edit").unwrap_err().contains("only one"));
        is(run(&mut s, "del edit", "edit"), "shell");
        assert_eq!(run(&mut s, "del 2 1", "shell"), Ok(None));
        run(&mut s, "switch hor 1 2", "edit").unwrap();
        assert_eq!(s.said(), "h 2,3 | picture:2 table:3 | shell:2 shell3:2");
        run(&mut s, "add line 1", "edit").unwrap();
        is(run(&mut s, "focus x -", "picture"), "picture");
        assert_eq!(s.border(5.0, 5.0, 1000, 700), None); // in the empty line
        run(&mut s, "del line 1", "edit").unwrap();
        assert!(run(&mut s, "del line", "edit").unwrap_err().contains("has panels"));
        for (w, want) in [("x", "shell"), ("y", "table"), ("y -", "picture"), ("2 2", "shell3"), ("table", "table")] {
            is(run(&mut s, &format!("focus {w}"), "picture"), want);
        }
        run(&mut s, "axis v", "edit").unwrap();
        is(run(&mut s, "focus y", "picture"), "shell");
        is(run(&mut s, "del shell3", "shell3"), "shell"); // the last: the one before it
    }

    #[test]
    fn rects_fill_the_window_and_drag() {
        let mut s = skin();
        for axis in ['h', 'v'] {
            s.axis = axis;
            let r = s.rects(1003, 701);
            assert_eq!(r.iter().map(|(_, r)| r[0] + r[2]).max(), Some(1003));
            assert_eq!(r.iter().map(|(_, r)| r[1] + r[3]).max(), Some(701));
            assert!(r.iter().map(|(_, r)| r[2] * r[3]).sum::<i64>() < 1003 * 701);
        }
        s.axis = 'h';
        let [_, _, w, h] = s.rects(1004, 704)[0].1;
        let at = |x: i64, y: i64| s.border(x as f64, y as f64, 1004, 704);
        assert_eq!((at(w + 2, 300), at(50, h + 2), at(50, 50)), (Some((None, 0)), Some((Some(0), 0)), None));
        s.drag((None, 0), &[3, 2], -100, 1004);
        assert_eq!(s.ratio, [50, 50]);
        s.drag((None, 0), &[3, 2], -9999, 1004);
        assert_eq!(s.ratio, [2, 98]);
    }

    #[test]
    fn saved() {
        let s = skin();
        assert_eq!(Skin::new(&s.doc()).unwrap().doc(), s.doc());
        for bad in [json!({}), json!({"columns": [[{"id": "a"}, {"id": "a"}]]}), json!({"columns": [[]], "ratio": [1, 2]}),
                    json!({"columns": [[{"id": "a", "ratio": 0}]]}), json!({"columns": [[{"id": "a", "ratio": true}]]}), json!({"columns": [[{"id": "1 x"}]]})] {
            assert!(Skin::new(&bad).is_err(), "{bad}");
        }
    }
}
