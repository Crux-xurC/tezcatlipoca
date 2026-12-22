//! The mouse: the border at a point, and a border dragged.
use super::*;

impl Skin {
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

    pub(super) fn items(&self, b: Border) -> Vec<(i64, bool)> {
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
