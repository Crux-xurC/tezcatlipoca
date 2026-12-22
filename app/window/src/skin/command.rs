//! The lines typed: `skin ...` and what they do to the skin (places taken, added, put, gone to).
use super::*;

impl Skin {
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
    pub(super) fn take(&mut self, (c, o, p): At) -> Spec {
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

    pub(super) fn line_of(&self, here: &str) -> usize {
        self.place(here).map_or(0, |p| p.0)
    }

    pub(super) fn line(&self, word: Option<&&str>, here: &str) -> Res<usize> {
        match word {
            Some(w) => Ok(number(w, 1, self.columns.len() as i64, "the line")? as usize - 1),
            None => Ok(self.line_of(here)),
        }
    }

    /// line order (or 1,2): a place, divided or not
    pub(super) fn cell_at(&self, a: &[&str]) -> Res<At> {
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

    pub(super) fn add(&mut self, place: &[&str], kind: &str, here: &str, catalogue: &Spec) -> Res<String> {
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
    pub(super) fn go(&self, here: &str, axis: &str, step: i64) -> Option<String> {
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
}
