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
mod border;
mod command;
#[cfg(test)]
mod tests;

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
}
