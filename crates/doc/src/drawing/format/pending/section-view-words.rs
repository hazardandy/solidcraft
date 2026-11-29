//! A section view's label prints `SECTION` before its letters (`SECTION A–A`), and a new section view
//! saves those words in its label (`words`), as a detail view saves `DETAIL`. An older drawing's
//! section views saved `VIEW`: here each one still printing `VIEW` is given `SECTION`, and words typed
//! over are kept. The last release warns about the newer format number, opens what it can read and
//! keeps the rest.
use serde_json::Value;

use crate::drawing::view::{SECTION_WORDS, VIEW_WORDS};

pub fn step(v: &mut Value) -> crate::Result<()> {
    let Some(views) = v.get_mut("views").and_then(Value::as_array_mut) else { return Ok(()) };
    for view in views.iter_mut().filter(|view| view.get("kind").and_then(|kind| kind.get("section")).is_some()) {
        if let Some(words) = view.get_mut("label").and_then(|label| label.get_mut("words")).filter(|words| words.as_str() == Some(VIEW_WORDS)) {
            *words = Value::from(SECTION_WORDS);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// A section view printing `VIEW` prints `SECTION`; one with words of its own, a projected view
    /// and a section view with no label are left as they were, and so is a drawing with no views.
    #[test]
    fn an_older_drawings_section_views_print_section() {
        let line = json!({"kind": "full", "points": [[0.0, 0.0], [10.0, 0.0]], "arrows": "left"});
        let label = |words: &str| json!({"letter": "A", "words": words, "scale_words": "SCALE"});
        let section = |id: &str, label: Option<serde_json::Value>| {
            let mut view = json!({"id": id, "sheet": "0000000000001", "kind": {"section": {"parent": "0000000000003", "line": line}}, "place": {"at": [100.0, 100.0]}});
            if let Some(label) = label {
                view["label"] = label;
            }
            view
        };
        let projected = json!({"id": "0000000000006", "sheet": "0000000000001", "kind": {"projected": {"parent": "0000000000003", "side": "right"}}, "place": {"at": [300.0, 60.0]}, "label": label("VIEW")});
        let mut v = json!({"views": [
            section("0000000000004", Some(label("VIEW"))),
            section("0000000000005", Some(label("CUT"))),
            projected.clone(),
            section("0000000000007", None),
        ]});
        super::step(&mut v).unwrap();
        assert_eq!(v["views"][0]["label"], label("SECTION"));
        assert_eq!(v["views"][1]["label"], label("CUT"));
        assert_eq!(v["views"][2], projected);
        assert!(v["views"][3].get("label").is_none());
        let mut empty = json!({"name": "Untitled"});
        super::step(&mut empty).unwrap();
        assert_eq!(empty, json!({"name": "Untitled"}));
    }
}
