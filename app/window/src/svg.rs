//! The text of an SVG, with the texts of some of its objects replaced. The file is never written.
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

pub struct Svg {
    source: String,
    /// id -> (where its own text is, what comes before and after a text put there)
    objects: HashMap<String, (Range<usize>, String, String)>,
    /// the ids of the paths, and their d
    pub paths: Vec<(String, String)>,
    /// id -> the text put in place of its own
    pub texts: BTreeMap<String, String>,
}

/// where the first text of an element is or would be, as ElementTree's .text: before its first child
fn own_text(source: &str, n: Node) -> (Range<usize>, String, String) {
    let all = n.range();
    let none = || (String::new(), String::new());
    if let Some(first) = n.first_child() {
        let at = first.range();
        let at = if first.is_text() { at } else { at.start..at.start };
        return (at, none().0, none().1);
    }
    let whole = &source[all.clone()];
    if whole.ends_with("/>") {
        let name: String = whole[1..].chars().take_while(|c| !c.is_whitespace() && *c != '/' && *c != '>').collect();
        return (all.end - 2..all.end, ">".into(), format!("</{name}>"));
    }
    let close = all.start + whole.rfind("</").unwrap_or(whole.len());
    (close..close, none().0, none().1)
}

impl Svg {
    pub fn new(source: String) -> Result<Svg, String> {
        let options = ParsingOptions { allow_dtd: true, ..Default::default() };
        let doc = Document::parse_with_options(&source, options).map_err(|e| e.to_string())?;
        let (mut objects, mut paths) = (HashMap::new(), vec![]);
        for n in doc.descendants().filter(Node::is_element) {
            let Some(id) = n.attribute("id").filter(|i| !i.is_empty()) else { continue };
            objects.insert(id.to_string(), own_text(&source, n));
            if let (true, Some(d)) = (n.has_tag_name(("http://www.w3.org/2000/svg", "path")), n.attribute("d")) {
                paths.push((id.to_string(), d.to_string()));
            }
        }
        drop(doc);
        Ok(Svg { source, objects, paths, texts: BTreeMap::new() })
    }

    pub fn has(&self, id: &str) -> bool {
        self.objects.contains_key(id)
    }

    pub fn text(&self) -> String {
        let mut cuts: Vec<_> = self.texts.iter().filter_map(|(id, t)| self.objects.get(id).map(|o| (o, t))).collect();
        cuts.sort_by_key(|((at, ..), _)| at.start);
        let (mut out, mut from) = (String::new(), 0);
        for ((at, before, after), t) in cuts {
            out.push_str(&self.source[from..at.start]);
            let t = t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            out.extend([before, &t, after].map(String::as_str));
            from = at.end;
        }
        out + &self.source[from..]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_replaced_and_put_back() {
        let src = r#"<svg xmlns="http://www.w3.org/2000/svg"><text id="a">one<tspan id="b">x</tspan></text><text id="c" x="1" /><text id="d"></text><text id="e"><tspan/></text><path id="p" d="M 0,0 L 1,1"/></svg>"#;
        let mut s = Svg::new(src.into()).unwrap();
        assert_eq!(s.text(), src);
        for (i, t) in [("a", "1<2"), ("b", "é"), ("c", "C"), ("d", "D"), ("e", "E"), ("nope", "z")] {
            s.texts.insert(i.into(), t.into());
        }
        let got = s.text();
        assert!(got.contains(r#"<text id="a">1&lt;2<tspan id="b">é</tspan></text><text id="c" x="1" >C</text><text id="d">D</text><text id="e">E<tspan/></text>"#), "{got}");
        Svg::new(got).unwrap();
        s.texts.clear();
        assert_eq!(s.text(), src);
        assert_eq!(s.paths, [("p".to_string(), "M 0,0 L 1,1".to_string())]);
    }
}
