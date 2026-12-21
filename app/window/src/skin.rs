//! The skin: which panels the window holds, where, and how large. tezcatl's frame, and its `skin ...` lines written the
//! same way, with one level more: the window is divided into lines along the main axis (h: columns side by side, v: rows)
//! (the primary split), each line into its places (secondary, across), and a place may be divided again along the main axis
//! into parts (tertiary). All by whole-number ratios. A place is the line, the order in it and the part, from 1; part 0 (or
//! none) is a place not divided: with h, 1,2,2 is the first column, its second row, and that row's second column.
//!
//! A panel may be folded: only its name is shown, a bar (BAR_X wide across x, BAR_Y high across y), and the others share
//! the rest. A line or a place whose panels are all folded is folded itself.
//!
//! Pure: a command changes this object only; the window compares the panels before and after and draws. Saved as JSON:
//!   {"name": "x", "axis": "h", "ratio": [3, 2], "columns": [[{"id": "shell", "ratio": 1, ...the panel's own keys},
//!                                                         {"ratio": 2, "parts": [{"id": "a", "ratio": 1}, {"id": "b", "ratio": 1, "fold": true}]}], ...]}
use regex_lite::Regex;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub type Spec = Map<String, Value>;
pub type Res<T> = Result<T, String>;

const MAX_LINES: usize = 26;
const MAX_RATIO: i64 = 1000;
pub const GAP: i64 = 4;
/// a folded panel's thickness: across x (wide enough to read its name), across y (one line of its name)
pub const BAR_X: i64 = 120;
pub const BAR_Y: i64 = 22;
/// a panel's own colours (keys of its spec): its frame, its name bar, a terminal's letters and background, the glow around them
pub const COLOURS: [&str; 5] = ["frame", "bar", "text", "back", "glow"];
pub const HELP: &str = "primary (main) 1,2 | secondary (sub) 1,2 [line] | tertiary (tert) 1,2 [line order] | axis h/v | \
equal [-m/-s/-t] | zoom [-m/-s/-t] [n] | unzoom | add [line [order [part]]] <panel> | add line [n] | del <panel> / <place> | \
del line [n] | move <panel> <place> | hide [<panel> / <place>] | show <panel> [<place>] | switch ver a b [line] | switch hor a b | switch ter a b [line order] | focus <panel> / <place> / x / x - / y / y - | \
fold [<panel> / all] | unfold [<panel> / all] | color [<panel> / <place>] frame/bar/text/back/glow <colour>/none | \
under [<panel> / <place>] <picture>/none | name <name> | save [name] | read <name> | list | window WxH/max/full/normal  \
(a place: line order [part], or 1,2,2; part 0: not divided)";

/// one place of a line: one panel, or parts side by side along the main axis
#[derive(Clone, Debug)]
pub struct Cell {
    pub ratio: i64,
    /// one: the place is not divided (its ratio key is not used)
    pub parts: Vec<Spec>,
}

impl Cell {
    fn split(&self) -> bool {
        self.parts.len() > 1
    }
    fn folded(&self) -> bool {
        self.parts.iter().all(folded)
    }
    fn items(&self) -> Vec<(i64, bool)> {
        self.parts.iter().map(|p| (ratio(p), folded(p))).collect()
    }
}

#[derive(Clone, Debug)]
pub struct Skin {
    pub name: String,
    pub axis: char,
    pub ratio: Vec<i64>,
    pub columns: Vec<Vec<Cell>>,
    /// the sizes before a zoom: the lines', and each panel's (its place's, its own as a part)
    pub before: Option<(Vec<i64>, HashMap<String, (i64, i64)>)>,
    /// panels out of the window, what runs in them going on (skin hide; skin show puts one back)
    pub hidden: Vec<Spec>,
}

/// where a panel is: its line, its place in the line, its part there (0-based; 0 in a place not divided)
pub type At = (usize, usize, usize);

/// a border: between two lines, between two places of a line, or between two parts of a place; the index before it
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Border {
    Lines(usize),
    Cells(usize, usize),
    Parts(usize, usize, usize),
}

pub fn id(p: &Spec) -> &str {
    p.get("id").and_then(Value::as_str).unwrap_or("")
}

pub fn folded(p: &Spec) -> bool {
    p.get("fold") == Some(&Value::Bool(true))
}

/// a colour as GTK's CSS and VTE take it: #rgb, #rrggbb (with alpha), a name, rgb(...) / rgba(...)
pub fn colour(word: &str) -> bool {
    Regex::new(r"^(#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})|[a-zA-Z]+|rgba?\([0-9., %]+\))$").unwrap().is_match(word)
}

fn join(n: &[i64]) -> String {
    n.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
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

/// -m, -s, -t, and the other words; none of the three: all of them
fn which<'a>(a: &[&'a str]) -> ([bool; 3], Vec<&'a str>) {
    let flags = ["-m", "-s", "-t"].map(|f| a.contains(&f));
    let any = flags.iter().any(|f| *f);
    (flags.map(|f| f || !any), a.iter().copied().filter(|w| !["-m", "-s", "-t"].contains(w)).collect())
}

/// 1,2,2 as three words; the other words as they are
fn spread<'a>(a: &[&'a str]) -> Vec<&'a str> {
    match a {
        [one] if one.contains(',') => one.split(',').collect(),
        _ => a.to_vec(),
    }
}

/// size cut by ratios with gaps between -> (start, length) each, the last to the very end. A folded one takes bar; when all
/// are folded none is (they share it all).
pub fn lay(size: i64, items: &[(i64, bool)], gap: i64, bar: i64) -> Vec<(i64, i64)> {
    let all = items.iter().all(|i| i.1);
    let bars = if all { 0 } else { items.iter().filter(|i| i.1).count() as i64 };
    let free = (size - gap * (items.len() as i64 - 1).max(0) - bar * bars).max(0);
    let total: i64 = items.iter().filter(|i| all || !i.1).map(|i| i.0).sum::<i64>().max(1);
    let (mut at, mut used, mut shared) = (0, 0, 0);
    items
        .iter()
        .map(|&(r, fold)| {
            let len = if fold && !all {
                bar
            } else {
                used += r;
                let upto = (free as f64 * used as f64 / total as f64).round_ties_even() as i64;
                let len = upto - shared;
                shared = upto;
                len
            };
            let out = (at, len.max(0));
            at += len.max(0) + gap;
            out
        })
        .collect()
}


fn even(values: &[i64]) -> i64 {
    if values.is_empty() { 1 } else { (values.iter().sum::<i64>() as f64 / values.len() as f64).round_ties_even().clamp(1.0, MAX_RATIO as f64) as i64 }
}

impl Skin {
    pub fn empty() -> Skin {
        Skin { name: String::new(), axis: 'h', ratio: vec![1], columns: vec![vec![]], before: None, hidden: vec![] }
    }

    pub fn new(doc: &Value) -> Res<Skin> {
        let cols = doc.get("columns").and_then(Value::as_array).filter(|c| !c.is_empty() && c.len() <= MAX_LINES);
        let cols = cols.ok_or("a skin has columns: [[panel, ...], ...]")?;
        let axis = match doc.get("axis").map(|a| a.as_str()) {
            None | Some(Some("h")) => 'h',
            Some(Some("v")) => 'v',
            _ => return Err("axis is h or v".into()),
        };
        let name_re = Regex::new("^[A-Za-z][A-Za-z0-9_-]*$").unwrap();
        let a_ratio = |v: Option<&Value>| match v {
            None => Ok(1),
            Some(r) => r.as_i64().filter(|n| (1..=MAX_RATIO).contains(n)).ok_or_else(|| format!("a ratio is a whole number, 1 to {MAX_RATIO}: {r}")),
        };
        let mut seen: Vec<String> = vec![];
        let mut panel = |p: &Value| -> Res<Spec> {
            let spec = p.as_object().filter(|s| name_re.is_match(id(s)));
            let mut spec = spec.ok_or_else(|| format!("a panel has an id (letters, digits, _ -): {p}"))?.clone();
            if seen.contains(&id(&spec).to_string()) {
                return Err(format!("the panel {} is there twice", id(&spec)));
            }
            if spec.get("fold").is_some_and(|f| !f.is_boolean()) {
                return Err(format!("fold is true or false: {p}"));
            }
            seen.push(id(&spec).to_string());
            let r = a_ratio(spec.get("ratio"))?;
            set_ratio(&mut spec, r);
            Ok(spec)
        };
        let mut columns = vec![];
        for col in cols {
            let mut line = vec![];
            for p in col.as_array().ok_or("a line is a list of places")? {
                let cell = match p.get("parts") {
                    Some(parts) => {
                        let parts = parts.as_array().filter(|a| !a.is_empty()).ok_or_else(|| format!("parts is a list of panels: {p}"))?;
                        let mut parts = parts.iter().map(&mut panel).collect::<Res<Vec<_>>>()?;
                        if parts.len() == 1 {
                            set_ratio(&mut parts[0], 1);
                        }
                        Cell { ratio: a_ratio(p.get("ratio"))?, parts }
                    }
                    None => {
                        let mut spec = panel(p)?;
                        let r = ratio(&spec);
                        set_ratio(&mut spec, 1);
                        Cell { ratio: r, parts: vec![spec] }
                    }
                };
                line.push(cell);
            }
            columns.push(line);
        }
        let given = doc.get("ratio").and_then(Value::as_array).cloned().unwrap_or_else(|| vec![json!(1); columns.len()]);
        let given = given.iter().map(|r| a_ratio(Some(r))).collect::<Res<Vec<_>>>()?;
        if given.len() != columns.len() {
            return Err(format!("ratio has {} numbers for {} columns", given.len(), columns.len()));
        }
        let hidden = doc.get("hidden").and_then(Value::as_array).map_or(&[][..], |a| a.as_slice());
        let hidden = hidden.iter().map(&mut panel).collect::<Res<Vec<_>>>()?;
        let name = doc.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        Ok(Skin { name, axis, ratio: given, columns, before: None, hidden })
    }

    pub fn doc(&self) -> Value {
        let cell = |c: &Cell| match c.split() {
            false => {
                let mut p = c.parts[0].clone();
                set_ratio(&mut p, c.ratio);
                Value::Object(p)
            }
            true => json!({"ratio": c.ratio, "parts": c.parts}),
        };
        let cols: Vec<Vec<Value>> = self.columns.iter().map(|col| col.iter().map(cell).collect()).collect();
        let mut out = json!({"name": self.name, "axis": self.axis.to_string(), "ratio": self.ratio, "columns": cols});
        if !self.hidden.is_empty() {
            out["hidden"] = json!(self.hidden);
        }
        out
    }

    /// the panels in the window and the hidden ones
    pub fn all(&self) -> impl Iterator<Item = &Spec> {
        self.panels().chain(self.hidden.iter())
    }

    pub fn panels(&self) -> impl Iterator<Item = &Spec> {
        self.columns.iter().flatten().flat_map(|c| c.parts.iter())
    }

    pub fn panels_mut(&mut self) -> impl Iterator<Item = &mut Spec> {
        self.columns.iter_mut().flatten().flat_map(|c| c.parts.iter_mut())
    }

    pub fn ids(&self) -> Vec<String> {
        self.panels().map(|p| id(p).to_string()).collect()
    }

    pub fn get(&self, ident: &str) -> Option<&Spec> {
        self.panels().find(|p| id(p) == ident)
    }

    pub fn place(&self, ident: &str) -> Option<At> {
        self.columns.iter().enumerate().find_map(|(c, col)| {
            col.iter().enumerate().find_map(|(o, cell)| cell.parts.iter().position(|p| id(p) == ident).map(|p| (c, o, p)))
        })
    }

    /// a place as people write it: 1,2 (not divided) or 1,2,2
    pub fn shown(&self, (c, o, p): At) -> String {
        if self.columns[c][o].split() { format!("{},{},{}", c + 1, o + 1, p + 1) } else { format!("{},{}", c + 1, o + 1) }
    }

    /// each panel: its id, its place, whether it is folded
    pub fn places(&self) -> Vec<(String, String, bool)> {
        self.panels().map(|p| (id(p).to_string(), self.shown(self.place(id(p)).unwrap()), folded(p))).collect()
    }

    /// line order [part] (or one word 1,2,2) -> where; part 0 or none in a place not divided
    fn spot(&self, a: &[&str]) -> Res<At> {
        let a = spread(a);
        let (line, order) = match a.as_slice() {
            [l, o] | [l, o, _] => (l, o),
            _ => return Err("a place is line order [part]".into()),
        };
        let c = number(line, 1, self.columns.len() as i64, "the line")? as usize - 1;
        if self.columns[c].is_empty() {
            return Err(format!("the line {} is empty", c + 1));
        }
        let o = number(order, 1, self.columns[c].len() as i64, "the order in the line")? as usize - 1;
        let cell = &self.columns[c][o];
        let part = a.get(2).filter(|w| **w != "0");
        match (part, cell.split()) {
            (None, false) => Ok((c, o, 0)),
            (None, true) => Err(format!("the place {},{} is divided: give its part (1 to {})", c + 1, o + 1, cell.parts.len())),
            (Some(w), _) => Ok((c, o, number(w, 1, cell.parts.len() as i64, "the part")? as usize - 1)),
        }
    }

    /// <panel> or a place
    fn named(&self, a: &[&str]) -> Res<At> {
        match a {
            [one] if !one.contains(',') => self.place(one).ok_or_else(|| format!("no panel {one} ({})", self.ids().join(", "))),
            _ => self.spot(a),
        }
    }

    pub fn said(&self) -> String {
        let part = |p: &Spec, r: i64| format!("{}:{}{}", id(p), r, if folded(p) { "~" } else { "" });
        let cell = |c: &Cell| match c.split() {
            false => part(&c.parts[0], c.ratio),
            true => format!("[{}]:{}", c.parts.iter().map(|p| part(p, ratio(p))).collect::<Vec<_>>().join(" "), c.ratio),
        };
        let line = |c: &Vec<Cell>| match c.is_empty() {
            true => "(empty)".to_string(),
            false => c.iter().map(cell).collect::<Vec<_>>().join(" "),
        };
        let nums = self.ratio.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        format!("{} {} | {}", self.axis, nums, self.columns.iter().map(line).collect::<Vec<_>>().join(" | "))
    }

    fn main_bar(&self) -> i64 {
        if self.axis == 'h' { BAR_X } else { BAR_Y }
    }

    fn other_bar(&self) -> i64 {
        if self.axis == 'h' { BAR_Y } else { BAR_X }
    }

    fn line_items(&self) -> Vec<(i64, bool)> {
        self.ratio.iter().zip(&self.columns).map(|(r, col)| (*r, !col.is_empty() && col.iter().all(Cell::folded))).collect()
    }

    fn cell_items(&self, c: usize) -> Vec<(i64, bool)> {
        self.columns[c].iter().map(|cell| (cell.ratio, cell.folded())).collect()
    }

    /// where each panel is: (id, [x, y, width, height])
    pub fn rects(&self, w: i64, h: i64) -> Vec<(String, [i64; 4])> {
        let (size, other) = if self.axis == 'h' { (w, h) } else { (h, w) };
        let mut out = vec![];
        for ((at, len), (c, col)) in lay(size, &self.line_items(), GAP, self.main_bar()).into_iter().zip(self.columns.iter().enumerate()) {
            for ((at2, len2), cell) in lay(other, &self.cell_items(c), GAP, self.other_bar()).into_iter().zip(col) {
                let parts = if cell.split() { lay(len, &cell.items(), GAP, self.main_bar()) } else { vec![(0, len)] };
                for ((at3, len3), p) in parts.into_iter().zip(&cell.parts) {
                    let (m, n) = (at + at3, len3);
                    out.push((id(p).to_string(), if self.axis == 'h' { [m, at2, n, len2] } else { [at2, m, len2, n] }));
                }
            }
        }
        out
    }

    fn snapshot(&self) -> (Vec<i64>, HashMap<String, (i64, i64)>) {
        let each = self.columns.iter().flatten().flat_map(|c| c.parts.iter().map(move |p| (id(p).to_string(), (c.ratio, ratio(p)))));
        (self.ratio.clone(), each.collect())
    }

    // -- the lines typed ------------------------------------------------------------------
    /// -> the panel to focus, if any
    pub fn command(&mut self, words: &[&str], here: Option<&str>, catalogue: &Spec) -> Res<Option<String>> {
        let Some((verb, a)) = words.split_first() else { return Ok(None) };
        if !["zoom", "unzoom", "focus", "name", "fold", "unfold"].contains(verb) {
            self.before = None;
        }
        let here_s = here.unwrap_or("");
        let how = |s: &str| Err(format!("skin {s}"));
        match (*verb, a) {
            ("main" | "primary", [word]) => self.ratio = ratios(word, self.columns.len(), &format!("the skin's lines (now {})", join(&self.ratio)))?,
            ("main" | "primary", _) => return how("primary 1,2"),
            ("sub" | "secondary", [word, rest @ ..]) if rest.len() < 2 => {
                let c = self.line(rest.first(), here_s)?;
                let now: Vec<i64> = self.columns[c].iter().map(|cell| cell.ratio).collect();
                let r = ratios(word, self.columns[c].len(), &format!("the line {} (now {})", c + 1, join(&now)))?;
                self.columns[c].iter_mut().zip(r).for_each(|(cell, r)| cell.ratio = r);
            }
            ("sub" | "secondary", _) => return how("secondary 1,2 [line]"),
            ("tert" | "tertiary", [word, rest @ ..]) => {
                let (c, o, _) = if rest.is_empty() { self.place(here_s).ok_or("no panel here")? } else { self.cell_at(rest)? };
                let cell = &mut self.columns[c][o];
                if !cell.split() {
                    return Err(format!("the place {},{} is not divided (skin add {},{},2 <panel>)", c + 1, o + 1, c + 1, o + 1));
                }
                let r = ratios(word, cell.parts.len(), &format!("the place {},{}", c + 1, o + 1))?;
                cell.parts.iter_mut().zip(r).for_each(|(p, r)| set_ratio(p, r));
            }
            ("tert" | "tertiary", _) => return how("tertiary 1,2 [line order]"),
            ("axis", ["h"]) => self.axis = 'h',
            ("axis", ["v"]) => self.axis = 'v',
            ("axis", _) => return how("axis h | v"),
            ("equal", a) => {
                let ([m, s, t], rest) = which(a);
                if !rest.is_empty() {
                    return how("equal [-m | -s | -t]");
                }
                if m {
                    self.ratio.fill(1);
                }
                let (c, o, _) = self.place(here_s).unwrap_or((0, 0, 0));
                if s {
                    self.columns[c].iter_mut().for_each(|cell| cell.ratio = 1);
                }
                if t && let Some(cell) = self.columns[c].get_mut(o) {
                    cell.parts.iter_mut().for_each(|p| set_ratio(p, 1));
                }
            }
            ("zoom", a) => {
                let ([m, s, t], rest) = which(a);
                if rest.len() > 1 {
                    return how("zoom [-m | -s | -t] [n]");
                }
                let times = rest.first().map_or(Ok(10), |w| number(w, 2, 100, "zoom"))?;
                let (c, o, p) = self.place(here_s).ok_or("no panel to zoom")?;
                self.restore();
                self.before = Some(self.snapshot());
                let one = |n: usize, at: usize| (0..n).map(|i| if i == at { times } else { 1 }).collect::<Vec<_>>();
                if m && self.ratio.len() > 1 {
                    self.ratio = one(self.ratio.len(), c);
                }
                if s {
                    let r = one(self.columns[c].len(), o);
                    self.columns[c].iter_mut().zip(r).for_each(|(cell, r)| cell.ratio = r);
                }
                let cell = &mut self.columns[c][o];
                if t && cell.split() {
                    let r = one(cell.parts.len(), p);
                    cell.parts.iter_mut().zip(r).for_each(|(p, r)| set_ratio(p, r));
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
            ("add", [place @ .., kind]) if spread(place).len() < 4 => return self.add(&spread(place), kind, here_s, catalogue).map(Some),
            ("add", _) => return how("add [line [order [part]]] <panel>"),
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
            ("del", a) if (1..=3).contains(&a.len()) => {
                let at = self.named(a)?;
                let order = self.ids();
                let gone = self.take(at);
                if here == Some(id(&gone)) {
                    let i = order.iter().position(|x| x == id(&gone)).unwrap();
                    return Ok(order.get(i + 1).or_else(|| order.get(i.wrapping_sub(1))).cloned());
                }
            }
            ("del", _) => return how("del <panel> | <place> | line [n]"),
            // taken out, then put as skin add puts one: the place is where it is afterwards; what runs in it goes on
            ("move", [who, place @ ..]) if !place.is_empty() && !who.contains(',') && spread(place).len() <= 3 => {
                let at = self.place(who).ok_or_else(|| format!("no panel {who} ({})", self.ids().join(", ")))?;
                let mut moved = self.clone();
                let spec = moved.take(at);
                moved.put(place, spec, here_s)?;
                *self = moved;
            }
            ("hide", a) if a.len() <= 3 => {
                let target = match a {
                    [] => here_s.to_string(),
                    _ => {
                        let (c, o, p) = self.named(a)?;
                        id(&self.columns[c][o].parts[p]).to_string()
                    }
                };
                let at = self.place(&target).ok_or("no panel here")?;
                let order = self.ids();
                let next = order.iter().position(|x| *x == target).and_then(|i| order.get(i + 1).or_else(|| order.get(i.wrapping_sub(1)))).cloned();
                let spec = self.take(at);
                self.hidden.push(spec);
                if target == here_s {
                    return Ok(next.filter(|n| !self.get(n).is_some_and(folded)).or_else(|| self.ids().into_iter().find(|i| !self.get(i).is_some_and(folded))));
                }
            }
            ("hide", _) => return how("hide [<panel> | <place>]"),
            ("show", [who, place @ ..]) if spread(place).len() <= 3 => {
                let n = self.hidden.iter().position(|p| id(p) == *who);
                let n = n.ok_or_else(|| format!("{who} is not hidden ({})", self.hidden.iter().map(|p| id(p).to_string()).collect::<Vec<_>>().join(", ")))?;
                let mut shown = self.clone();
                let spec = shown.hidden.remove(n);
                shown.put(place, spec, here_s)?;
                *self = shown;
                return Ok(Some(who.to_string()));
            }
            ("show", _) => return how("show <panel> [<place>] (a hidden one; no place: the line here)"),
            ("move", _) => return how("move <panel> <place> (line [order [part]], or 1,2,2)"),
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
            ("switch", ["ter", x, y, rest @ ..]) => {
                let (c, o, _) = if rest.is_empty() { self.place(here_s).ok_or("no panel here")? } else { self.cell_at(rest)? };
                let n = self.columns[c][o].parts.len() as i64;
                let (x, y) = (number(x, 1, n, "the part")? as usize - 1, number(y, 1, n, "the part")? as usize - 1);
                self.columns[c][o].parts.swap(x, y);
            }
            ("switch", _) => return how("switch ver a b [line] | hor a b | ter a b [line order]"),
            ("focus", [axis @ ("x" | "y")]) => return Ok(self.go(here_s, axis, 1)),
            ("focus", [axis @ ("x" | "y"), "-"]) => return Ok(self.go(here_s, axis, -1)),
            ("focus", a) if (1..=3).contains(&a.len()) => {
                let (c, o, p) = self.named(a)?;
                return Ok(Some(id(&self.columns[c][o].parts[p]).to_string()));
            }
            ("focus", _) => return how("focus <panel> | <place> | x | x - | y | y -"),
            ("fold" | "unfold", a) if a.len() <= 3 => {
                let fold = *verb == "fold";
                let targets: Vec<String> = match a {
                    [] => vec![self.place(here_s).map(|_| here_s.to_string()).ok_or("no panel here")?],
                    ["all"] => self.ids().into_iter().filter(|i| !fold || i != here_s).collect(),
                    _ => {
                        let (c, o, p) = self.named(a)?;
                        vec![id(&self.columns[c][o].parts[p]).to_string()]
                    }
                };
                for p in self.panels_mut().filter(|p| targets.iter().any(|t| t == id(p))) {
                    if fold { p.insert("fold".into(), true.into()) } else { p.shift_remove("fold") };
                }
                if fold && targets.iter().any(|t| t == here_s) {
                    // away from the one folded: the next open one, else the one before
                    let order = self.ids();
                    let open = |i: &&String| !self.get(i).is_some_and(folded);
                    let at = order.iter().position(|x| x == here_s).unwrap_or(0);
                    return Ok(order[at + 1..].iter().find(open).or_else(|| order[..at].iter().rev().find(open)).cloned());
                }
            }
            ("fold" | "unfold", _) => return how("fold [<panel> | <place> | all] | unfold [...]"),
            ("color" | "colour", [at @ .., what, value]) if at.len() <= 3 && COLOURS.contains(what) => {
                let i = match at {
                    [] => self.place(here_s).map(|_| here_s.to_string()).ok_or("no panel here")?,
                    _ => {
                        let (c, o, p) = self.named(at)?;
                        id(&self.columns[c][o].parts[p]).to_string()
                    }
                };
                if *value != "none" && !colour(value) {
                    return Err(format!("no colour {value} (#rrggbb, #rgb, a name such as orange, or none)"));
                }
                let p = self.panels_mut().find(|p| id(p) == i).unwrap();
                if *value == "none" { p.shift_remove(*what) } else { p.insert(what.to_string(), json!(value)) };
            }
            ("color" | "colour", _) => return how("color [<panel> | <place>] frame | bar | text | back | glow <colour> | none"),
            ("under", [at @ .., value]) if at.len() <= 3 => {
                let i = match at {
                    [] => self.place(here_s).map(|_| here_s.to_string()).ok_or("no panel here")?,
                    _ => {
                        let (c, o, p) = self.named(at)?;
                        id(&self.columns[c][o].parts[p]).to_string()
                    }
                };
                if *value != "none" {
                    if !(value.starts_with('/') || value.starts_with('~')) {
                        return Err(format!("{value}: a whole path (/... or ~/...; tzp grid make ... -k keeps one in the kill ring)"));
                    }
                    if !std::path::Path::new(&crate::term::home(value)).is_file() {
                        return Err(format!("no picture {value} (tzp grid make W H PATH makes a grid)"));
                    }
                }
                let p = self.panels_mut().find(|p| id(p) == i).unwrap();
                if *value == "none" { p.shift_remove("under") } else { p.insert("under".into(), json!(value)) };
            }
            ("under", _) => return how("under [<panel> | <place>] <picture> | none"),
            ("name", [name]) => self.name = name.to_string(),
            _ => return Err(format!("no skin {} (skin {HELP})", words.join(" "))),
        }
        Ok(None)
    }

    /// a panel out of its place: a place left empty goes, a part left alone is the place whole again
    fn take(&mut self, (c, o, p): At) -> Spec {
        let cell = &mut self.columns[c][o];
        let gone = cell.parts.remove(p);
        match cell.parts.len() {
            0 => {
                self.columns[c].remove(o);
            }
            1 => set_ratio(&mut cell.parts[0], 1),
            _ => {}
        }
        gone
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

    /// line order (or 1,2): a place, divided or not
    fn cell_at(&self, a: &[&str]) -> Res<At> {
        let a = spread(a);
        let [line, order] = a.as_slice() else { return Err("a place is line order".into()) };
        let c = number(line, 1, self.columns.len() as i64, "the line")? as usize - 1;
        let o = number(order, 1, self.columns[c].len().max(1) as i64, "the order in the line")? as usize - 1;
        self.columns[c].get(o).map(|_| (c, o, 0)).ok_or_else(|| format!("the line {} is empty", c + 1))
    }

    pub fn restore(&mut self) {
        if let Some((main, each)) = self.before.take() {
            self.ratio = main;
            for cell in self.columns.iter_mut().flatten() {
                for p in cell.parts.iter_mut() {
                    if let Some((c, n)) = each.get(id(p)) {
                        cell.ratio = *c;
                        set_ratio(p, *n);
                    }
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
        let (mut spec, ids) = (spec.clone(), self.all().map(|p| id(p).to_string()).collect::<Vec<_>>());
        spec.shift_remove("doc");
        if spec.shift_remove("once") == Some(Value::Bool(true)) && ids.iter().any(|i| i == kind) {
            return Err(format!("{kind} is there, and there is only one"));
        }
        let ident = std::iter::once(kind.to_string()).chain((2..).map(|n| format!("{kind}{n}"))).find(|i| !ids.contains(i)).unwrap();
        spec.insert("id".into(), ident.clone().into());
        self.put(place, spec, here)
    }

    /// a panel given whole (its id, its keys), at a place as skin add takes it; "new" (alone): on a line of its own, made at the end
    pub fn put(&mut self, place: &[&str], mut spec: Spec, here: &str) -> Res<String> {
        let ident = id(&spec).to_string();
        if !Regex::new("^[A-Za-z][A-Za-z0-9_-]*$").unwrap().is_match(&ident) {
            return Err(format!("a panel has an id (letters, digits, _ -): {ident:?}"));
        }
        if self.all().any(|p| id(p) == ident) {
            return Err(format!("the panel {ident} is there already{}", if self.hidden.iter().any(|p| id(p) == ident) { " (hidden: skin show)" } else { "" }));
        }
        if spec.get("fold").is_some_and(|f| !f.is_boolean()) {
            return Err("fold is true or false".into());
        }
        let line;
        let place = match place {
            ["new"] => {
                self.command(&["add", "line"], Some(here), &Spec::new())?;
                line = self.columns.len().to_string();
                vec![line.as_str()]
            }
            _ => spread(place),
        };
        if place.len() > 3 {
            return Err("a place is line order [part]".into());
        }
        let c = match place.first() {
            Some(w) => number(w, 1, self.columns.len() as i64, "the line (skin add line makes one)")? as usize - 1,
            None => self.line_of(here),
        };
        let n = self.columns[c].len();
        let part = place.get(2).filter(|w| **w != "0");
        match part {
            None => {
                let o = place.get(1).map_or(Ok(n as i64 + 1), |w| number(w, 1, n as i64 + 1, "the order in the line"))? as usize - 1;
                set_ratio(&mut spec, 1);
                let share = even(&self.columns[c].iter().map(|c| c.ratio).collect::<Vec<_>>());
                self.columns[c].insert(o, Cell { ratio: share, parts: vec![spec] });
            }
            Some(w) => {
                let o = number(place[1], 1, n.max(1) as i64, "the order in the line (a part goes into a place that is there)")? as usize - 1;
                let cell = self.columns[c].get_mut(o).ok_or_else(|| format!("the line {} is empty", c + 1))?;
                let m = cell.parts.len();
                let p = number(w, 1, m as i64 + 1, "the part")? as usize - 1;
                if m == 1 {
                    set_ratio(&mut cell.parts[0], 1);
                }
                set_ratio(&mut spec, even(&cell.items().iter().map(|i| i.0).collect::<Vec<_>>()));
                cell.parts.insert(p, spec);
            }
        }
        self.before = None;
        Ok(ident)
    }

    /// the panel next to here that way: the nearest whose side faces here's
    fn go(&self, here: &str, axis: &str, step: i64) -> Option<String> {
        let rects = self.rects(1600, 1000);
        let Some((_, me)) = rects.iter().find(|(i, _)| i == here) else { return self.ids().first().cloned() };
        let (a, b) = if axis == "x" { (0, 1) } else { (1, 0) };
        let mid = me[b] as f64 + me[b + 2] as f64 / 2.0;
        let best = rects
            .iter()
            .filter(|(i, r)| {
                let beyond = if step > 0 { r[a] >= me[a] + me[a + 2] } else { r[a] + r[a + 2] <= me[a] };
                let overlap = r[b].max(me[b]) < (r[b] + r[b + 2]).min(me[b] + me[b + 2]);
                i != here && beyond && overlap
            })
            .min_by_key(|(_, r)| {
                let gap = if step > 0 { r[a] - (me[a] + me[a + 2]) } else { me[a] - (r[a] + r[a + 2]) };
                let (from, to) = (r[b] as f64, (r[b] + r[b + 2]) as f64);
                let off = if mid < from { from - mid } else if mid > to { mid - to } else { 0.0 } as i64;
                (gap, off, r[b])
            });
        Some(best.map_or_else(|| here.to_string(), |(i, _)| i.clone()))
    }

    // -- the mouse ----------------------------------------------------------------------------
    /// the border at a point: which, whether it moves along x, and the size of what it divides
    pub fn border(&self, x: f64, y: f64, w: i64, h: i64) -> Option<(Border, bool, i64)> {
        let ((main, sub), (size, other)) = if self.axis == 'h' { ((x, y), (w, h)) } else { ((y, x), (h, w)) };
        let hit = |parts: &[(i64, i64)], items: &[(i64, bool)], v: f64| {
            let slack = 3.0;
            let i = parts[..parts.len().max(1) - 1].iter().position(|(at, n)| ((at + n) as f64 - slack..=(at + n + GAP) as f64 + slack).contains(&v))?;
            // not beside a folded one: it has no size to give
            (!items[i].1 && !items[i + 1].1).then_some(i)
        };
        let inside = |parts: &[(i64, i64)], v: f64| parts.iter().position(|(at, n)| (*at as f64..=(at + n) as f64).contains(&v));
        let along = self.axis == 'h';
        let items = self.line_items();
        let lines = lay(size, &items, GAP, self.main_bar());
        if let Some(i) = hit(&lines, &items, main) {
            return Some((Border::Lines(i), along, size));
        }
        let c = inside(&lines, main)?;
        if self.columns[c].is_empty() {
            return None;
        }
        let items = self.cell_items(c);
        let cells = lay(other, &items, GAP, self.other_bar());
        if let Some(i) = hit(&cells, &items, sub) {
            return Some((Border::Cells(c, i), !along, other));
        }
        let o = inside(&cells, sub)?;
        let cell = &self.columns[c][o];
        if !cell.split() {
            return None;
        }
        let items = cell.items();
        let parts = lay(lines[c].1, &items, GAP, self.main_bar());
        hit(&parts, &items, main - lines[c].0 as f64).map(|i| (Border::Parts(c, o, i), along, lines[c].1))
    }

    fn items(&self, b: Border) -> Vec<(i64, bool)> {
        match b {
            Border::Lines(_) => self.line_items(),
            Border::Cells(c, _) => self.columns.get(c).map_or(vec![], |_| self.cell_items(c)),
            Border::Parts(c, o, _) => self.columns.get(c).and_then(|l| l.get(o)).map_or(vec![], Cell::items),
        }
    }

    /// the ratios a border is between
    pub fn beside(&self, b: Border) -> Vec<i64> {
        self.items(b).iter().map(|i| i.0).collect()
    }

    /// is there still such a border, between as many
    pub fn beside_is(&self, b: Border, count: usize) -> bool {
        self.items(b).len() == count
    }

    /// start: the ratios when the border was taken; by: pixels moved since; size: of what it divides -> the ratios now, in
    /// hundredths (a folded one's kept in proportion)
    pub fn drag(&mut self, b: Border, start: &[i64], by: i64, size: i64) {
        let (i, bar) = match b {
            Border::Lines(i) => (i, self.main_bar()),
            Border::Cells(_, i) => (i, self.other_bar()),
            Border::Parts(_, _, i) => (i, self.main_bar()),
        };
        let items: Vec<(i64, bool)> = start.iter().zip(self.items(b)).map(|(r, (_, f))| (*r, f)).collect();
        if i + 1 >= items.len() || items[i].1 || items[i + 1].1 {
            return;
        }
        let mut n: Vec<i64> = lay(size, &items, GAP, bar).iter().map(|p| p.1).collect();
        let by = by.min(n[i + 1] - 20).max(20 - n[i]);
        n[i] += by;
        n[i + 1] -= by;
        let open = |k: usize| !items[k].1 || items.iter().all(|x| x.1);
        let total = (0..n.len()).filter(|k| open(*k)).map(|k| n[k]).sum::<i64>().max(1) as f64;
        let mut now: Vec<i64> = (0..n.len()).map(|k| if open(k) { ((100 * n[k]) as f64 / total).round_ties_even().max(1.0) as i64 } else { 0 }).collect();
        let (was, is) = (0..n.len()).filter(|k| open(*k)).fold((0, 0), |(w, s), k| (w + items[k].0, s + now[k]));
        for k in (0..n.len()).filter(|k| !open(*k)) {
            now[k] = ((items[k].0 * is) as f64 / was.max(1) as f64).round_ties_even().clamp(1.0, MAX_RATIO as f64) as i64;
        }
        self.before = None;
        match b {
            Border::Lines(_) => self.ratio = now,
            Border::Cells(c, _) => self.columns[c].iter_mut().zip(now).for_each(|(cell, r)| cell.ratio = r),
            Border::Parts(c, o, _) => self.columns[c][o].parts.iter_mut().zip(now).for_each(|(p, r)| set_ratio(p, r)),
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
        let cat = json!({"shell": {"doc": "a shell"}, "edit": {"cmd": ["kak"], "once": true}});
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
        assert_eq!(said("primary 2,3", "edit"), "h 2,3 | edit:1 shell:1 | picture:5 table:1");
        for bad in ["main 1", "main 0,1", "main a,b", "sub 1,2 9", "zoom 1", "unzoom", "nope", "add", "switch ver 1 9", "del", "focus", "add line x", "sub",
                    "tert 1,2", "tert 1,2 1 1", "add 1 1 3 shell", "fold 9 9", "del 1,1,2"] {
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
        assert!(!s.get("shell3").unwrap().contains_key("doc"));
        is(run(&mut s, "del edit", "edit"), "shell");
        assert_eq!(run(&mut s, "del 2 1", "shell"), Ok(None));
        run(&mut s, "switch hor 1 2", "edit").unwrap();
        assert_eq!(s.said(), "h 2,3 | picture:2 table:3 | shell:2 shell3:2");
        run(&mut s, "add line 1", "edit").unwrap();
        is(run(&mut s, "focus x -", "picture"), "picture");
        assert_eq!(s.border(5.0, 5.0, 1000, 700), None); // in the empty line
        run(&mut s, "del line 1", "edit").unwrap();
        assert!(run(&mut s, "del line", "edit").unwrap_err().contains("has panels"));
        for (w, want) in [("x", "shell"), ("y", "table"), ("y -", "picture"), ("2 2", "shell3"), ("2,2", "shell3"), ("table", "table")] {
            is(run(&mut s, &format!("focus {w}"), "picture"), want);
        }
        run(&mut s, "axis v", "edit").unwrap();
        is(run(&mut s, "focus y", "picture"), "shell");
        is(run(&mut s, "del shell3", "shell3"), "shell"); // the last: the one before it
    }

    #[test]
    fn a_third_level() {
        let mut s = skin();
        // 1,2,2: the first column, its second row, that row's second column
        assert_eq!(run(&mut s, "add 1,2,2 shell", "edit"), Ok(Some("shell2".into())));
        assert_eq!(s.said(), "h 3,2 | edit:3 [shell:1 shell2:1]:2 | picture:2 table:3");
        assert_eq!(s.places()[2], ("shell2".to_string(), "1,2,2".to_string(), false));
        run(&mut s, "tert 1,3", "shell").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3 [shell:1 shell2:3]:2 | picture:2 table:3");
        let r: HashMap<String, [i64; 4]> = s.rects(1004, 704).into_iter().collect();
        assert_eq!(r["shell"][1], r["shell2"][1]); // side by side
        assert!(r["shell"][0] < r["shell2"][0] && r["shell2"][0] + r["shell2"][2] == r["edit"][2]);
        assert_eq!(run(&mut s, "focus x", "shell"), Ok(Some("shell2".into())));
        assert_eq!(run(&mut s, "focus x", "shell2"), Ok(Some("table".into())));
        assert_eq!(run(&mut s, "focus y -", "shell2"), Ok(Some("edit".into())));
        assert_eq!(run(&mut s, "focus 1 2 2", "edit"), Ok(Some("shell2".into())));
        assert!(run(&mut s, "focus 1,2", "edit").unwrap_err().contains("divided"));
        run(&mut s, "switch ter 1 2 1 2", "edit").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3 [shell2:3 shell:1]:2 | picture:2 table:3");
        run(&mut s, "zoom -t", "shell").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3 [shell2:1 shell:10]:2 | picture:2 table:3");
        run(&mut s, "unzoom", "shell").unwrap();
        let again = Skin::new(&s.doc()).unwrap();
        assert_eq!(again.said(), s.said());
        run(&mut s, "del shell2", "edit").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3 shell:2 | picture:2 table:3");
        // a border between parts
        run(&mut s, "add 1,2,2 shell", "edit").unwrap();
        let r: HashMap<String, [i64; 4]> = s.rects(1004, 704).into_iter().collect();
        let [x, y, w, _] = r["shell"];
        let (b, across, size) = s.border((x + w + 2) as f64, (y + 10) as f64, 1004, 704).unwrap();
        assert_eq!((b, across, size), (Border::Parts(0, 1, 0), true, r["edit"][2]));
        s.drag(b, &s.beside(b), 100, size);
        assert!(s.columns[0][1].parts[0]["ratio"].as_i64() > s.columns[0][1].parts[1]["ratio"].as_i64());
    }

    #[test]
    fn folded() {
        let mut s = skin();
        assert_eq!(run(&mut s, "fold", "shell"), Ok(Some("picture".into())));
        assert_eq!(s.said(), "h 3,2 | edit:3 shell:2~ | picture:2 table:3");
        let r: HashMap<String, [i64; 4]> = s.rects(1000, 700).into_iter().collect();
        assert_eq!(r["shell"][3], BAR_Y);
        assert_eq!(r["edit"][3], 700 - BAR_Y - GAP);
        // a line all folded is a bar itself
        run(&mut s, "fold edit", "picture").unwrap();
        let r: HashMap<String, [i64; 4]> = s.rects(1000, 700).into_iter().collect();
        assert_eq!(r["edit"][2], BAR_X);
        assert_eq!(r["picture"][2], 1000 - BAR_X - GAP);
        assert_eq!(r["edit"][3] + r["shell"][3] + GAP, 700); // all folded in it: they share it
        assert_eq!(s.border((BAR_X + 2) as f64, 50.0, 1000, 700), None);
        run(&mut s, "unfold all", "picture").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3 shell:2 | picture:2 table:3");
        run(&mut s, "fold all", "picture").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3~ shell:2~ | picture:2 table:3~");
        assert_eq!(Skin::new(&s.doc()).unwrap().said(), s.said());
        // dragging beside a folded one keeps its share in proportion
        run(&mut s, "unfold table", "picture").unwrap();
        run(&mut s, "add 2 shell", "picture").unwrap();
        run(&mut s, "fold shell2", "picture").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3~ shell:2~ | picture:2 table:3 shell2:2~");
        s.drag(Border::Cells(1, 0), &[2, 3, 2], 30, 700);
        let r: Vec<i64> = s.columns[1].iter().map(|c| c.ratio).collect();
        // picture grew; shell2 stays at 2 to the open ones' 5
        assert!(r[0] * 3 > r[1] * 2 && (r[2] * 5 - 2 * (r[0] + r[1])).abs() <= 5, "{r:?}");
    }

    #[test]
    fn moved() {
        let mut s = skin();
        run(&mut s, "fold shell", "edit").unwrap();
        run(&mut s, "color shell frame red", "edit").unwrap();
        run(&mut s, "move shell 2,1", "edit").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3 | shell:2~ picture:2 table:3");
        assert_eq!(s.get("shell").unwrap()["frame"], "red");
        run(&mut s, "move shell 2 2 2", "edit").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3 | picture:2 [table:1 shell:1~]:3");
        assert_eq!(s.shown(s.place("shell").unwrap()), "2,2,2");
        run(&mut s, "move picture 1", "edit").unwrap();
        assert_eq!(s.said(), "h 3,2 | edit:3 picture:3 | [table:1 shell:1~]:3");
        let before = s.said();
        assert!(run(&mut s, "move shell 9", "edit").is_err());
        assert!(run(&mut s, "move nobody 1", "edit").is_err());
        assert_eq!(s.said(), before);
    }

    #[test]
    fn hidden() {
        let mut s = skin();
        assert_eq!(run(&mut s, "hide", "shell"), Ok(Some("picture".into())));
        assert_eq!(s.said(), "h 3,2 | edit:3 | picture:2 table:3");
        assert!(s.get("shell").is_none() && s.all().any(|p| id(p) == "shell"));
        let again = Skin::new(&s.doc()).unwrap();
        assert_eq!(again.hidden.len(), 1);
        assert!(run(&mut s, "add 1 shell", "edit").unwrap() == Some("shell2".into()));
        assert!(run(&mut s, "show nobody", "edit").is_err());
        assert_eq!(run(&mut s, "show shell 2,1", "edit"), Ok(Some("shell".into())));
        assert_eq!(s.said(), "h 3,2 | edit:3 shell2:3 | shell:2 picture:2 table:3");
        assert!(s.hidden.is_empty());
        assert!(run(&mut s, "main 1,2,3", "edit").unwrap_err().contains("now 3,2"));
    }

    #[test]
    fn colours() {
        let mut s = skin();
        run(&mut s, "color frame #ff8800", "shell").unwrap();
        run(&mut s, "color 2 1 text orange", "shell").unwrap();
        assert_eq!(s.get("shell").unwrap()["frame"], "#ff8800");
        assert_eq!(s.get("picture").unwrap()["text"], "orange");
        assert!(run(&mut s, "color shell frame red;x", "shell").is_err());
        assert!(run(&mut s, "color shell paint red", "shell").is_err());
        assert_eq!(Skin::new(&s.doc()).unwrap().get("shell").unwrap()["frame"], "#ff8800");
        run(&mut s, "color shell frame none", "edit").unwrap();
        assert!(s.get("shell").unwrap().get("frame").is_none());
        assert!(colour("rgba(10, 20, 30, 0.5)") && colour("#abc") && !colour("#abcde") && !colour("red}"));
    }

    #[test]
    fn under() {
        let mut s = skin();
        let pic = std::env::temp_dir().join(format!("tzp-under-{}.svg", std::process::id()));
        std::fs::write(&pic, "<svg/>").unwrap();
        let pic = pic.display().to_string();
        run(&mut s, &format!("under {pic}"), "shell").unwrap();
        run(&mut s, &format!("under 2 1 {pic}"), "shell").unwrap();
        assert_eq!(s.get("shell").unwrap()["under"], pic.as_str());
        assert_eq!(s.get("picture").unwrap()["under"], pic.as_str());
        assert!(run(&mut s, "under shell grid.svg", "shell").unwrap_err().contains("a whole path"));
        assert!(run(&mut s, "under shell /no/such.svg", "shell").unwrap_err().contains("no picture"));
        assert_eq!(Skin::new(&s.doc()).unwrap().get("shell").unwrap()["under"], pic.as_str());
        run(&mut s, "under shell none", "edit").unwrap();
        assert!(s.get("shell").unwrap().get("under").is_none());
        std::fs::remove_file(&pic).unwrap();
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
        let at = |x: i64, y: i64| s.border(x as f64, y as f64, 1004, 704).map(|b| b.0);
        assert_eq!((at(w + 2, 300), at(50, h + 2), at(50, 50)), (Some(Border::Lines(0)), Some(Border::Cells(0, 0)), None));
        s.drag(Border::Lines(0), &[3, 2], -100, 1004);
        assert_eq!(s.ratio, [50, 50]);
        s.drag(Border::Lines(0), &[3, 2], -9999, 1004);
        assert_eq!(s.ratio, [2, 98]);
    }

    #[test]
    fn put_whole() {
        let mut s = skin();
        let spec = |i: &str| json!({"id": i, "cmd": ["witness", "pane", "w", i], "doc": "a target"}).as_object().unwrap().clone();
        assert_eq!(s.put(&["new"], spec("flow"), "edit"), Ok("flow".into()));
        assert_eq!(s.put(&["3"], spec("w-a"), "edit"), Ok("w-a".into()));
        assert_eq!(s.said(), "h 3,2,1 | edit:3 shell:2 | picture:2 table:3 | flow:1 w-a:1");
        assert!(s.get("w-a").unwrap().contains_key("doc"));
        assert!(s.put(&[], spec("w-a"), "edit").unwrap_err().contains("already"));
        assert!(s.put(&[], spec("1x"), "edit").is_err());
        assert!(s.put(&["1", "2", "3", "4"], spec("b"), "edit").is_err());
    }

    #[test]
    fn the_skins_shipped() {
        for doc in [include_str!("../../layouts/default.json"), include_str!("../../layouts/xipe.json"), include_str!("../../layouts/all.json")] {
            let s = Skin::new(&serde_json::from_str(doc).unwrap()).unwrap();
            assert_eq!(Skin::new(&s.doc()).unwrap().doc(), s.doc());
        }
        let all = Skin::new(&serde_json::from_str(include_str!("../../layouts/all.json")).unwrap()).unwrap();
        assert_eq!(all.places()[2], ("claude".to_string(), "1,2,2".to_string(), true));
        let r: HashMap<String, [i64; 4]> = all.rects(1400, 860).into_iter().collect();
        assert!(r["panels"][3] > 400, "the one open in its line takes what the folded leave: {:?}", r["panels"]);
    }

    #[test]
    fn saved() {
        let s = skin();
        assert_eq!(Skin::new(&s.doc()).unwrap().doc(), s.doc());
        for bad in [json!({}), json!({"columns": [[{"id": "a"}, {"id": "a"}]]}), json!({"columns": [[]], "ratio": [1, 2]}),
                    json!({"columns": [[{"id": "a", "ratio": 0}]]}), json!({"columns": [[{"id": "a", "ratio": true}]]}), json!({"columns": [[{"id": "1 x"}]]}),
                    json!({"columns": [[{"parts": []}]]}), json!({"columns": [[{"id": "a", "fold": 1}]]}),
                    json!({"columns": [[{"parts": [{"id": "a"}, {"id": "a"}]}]]})] {
            assert!(Skin::new(&bad).is_err(), "{bad}");
        }
        let one = Skin::new(&json!({"columns": [[{"ratio": 2, "parts": [{"id": "a", "ratio": 5}]}]]})).unwrap();
        assert_eq!(one.said(), "h 1 | a:2");
    }
}
