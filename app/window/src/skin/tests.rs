//! The skin's tests: every line, the rectangles, and the skins shipped.
use super::*;

fn skin() -> Skin {
    Skin::new(&serde_json::from_str(include_str!("../../../layouts/default.json")).unwrap()).unwrap()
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
    for doc in [include_str!("../../../layouts/default.json"), include_str!("../../../layouts/xipe.json"), include_str!("../../../layouts/all.json")] {
        let s = Skin::new(&serde_json::from_str(doc).unwrap()).unwrap();
        assert_eq!(Skin::new(&s.doc()).unwrap().doc(), s.doc());
    }
    let all = Skin::new(&serde_json::from_str(include_str!("../../../layouts/all.json")).unwrap()).unwrap();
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
