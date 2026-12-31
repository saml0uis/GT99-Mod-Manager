use serde::Deserialize;

use super::*;
use crate::insert::Ordered;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Inner {
    #[serde(default)]
    a: Option<u32>,
    #[serde(default)]
    b: Option<String>,
    #[serde(default)]
    deep: Option<Ordered<u32>>,
}

impl PartialEq for Ordered<u32> {
    fn eq(&self, o: &Self) -> bool {
        let pairs = |x: &Self| x.0.iter().map(|(k, v)| (k.clone(), v.value)).collect::<Vec<_>>();
        pairs(self) == pairs(o)
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Doc {
    name: String,
    #[serde(default)]
    inner: Option<Inner>,
    #[serde(default)]
    list: Vec<u32>,
    #[serde(default)]
    rows: Vec<Inner>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    pace: Option<f64>,
}

const LEAGUE: &str = "the league's values";
const PAGE: &str = "the page's values";

fn merged(layers: &[(&str, &str, &str)]) -> Merged {
    let trees: Vec<Tree> = layers.iter().map(|(file, _, text)| tree(file, text).unwrap()).collect();
    let all: Vec<Layer<'_>> =
        layers.iter().zip(&trees).map(|((file, what, _), tree)| Layer { file, what, tree }).collect();
    merge(&all)
}

fn order(d: &Doc) -> Vec<(&str, u32)> {
    let deep = d.inner.as_ref().and_then(|i| i.deep.as_ref());
    deep.map(|o| o.0.iter().map(|(k, v)| (k.as_str(), v.value)).collect()).unwrap_or_default()
}

#[test]
fn one_layer_reads_as_its_file() {
    let text = "name: \"A \\\"Cup\\\" # x\"   # a comment\ninner:\n  a: 2\n  b: 'it''s'\n  deep: { x: 1, \"y z\": 2 }\n\
        list: [3, 4]\nrows:\n  - a: 1\n  - { b: no }\n  - {}\ntext: |\n  two\n  lines\npace: 83.50\n";
    let own: Doc = yaml::from_str("e.yaml", text).unwrap();
    let m = merged(&[("e.yaml", "", text)]);
    assert_eq!(m.read::<Doc>().unwrap(), own, "{}", m.text());
    assert_eq!(own.text.as_deref(), Some("two\nlines\n"));
    assert_eq!(own.rows[1].b.as_deref(), Some("no"));
    // text that looks like a number stays text
    let m = merged(&[("e.yaml", "", "name: 010\ninner: { b: 1e3 }\n")]);
    let d: Doc = m.read().unwrap();
    assert_eq!((d.name.as_str(), d.inner.unwrap().b.as_deref()), ("010", Some("1e3")));
    // a document without fields
    let m = merged(&[("e.yaml", "", "{}\n")]);
    assert!(m.read::<Doc>().unwrap_err().starts_with("e.yaml:"), "{}", m.text());
    assert!(tree("e.yaml", "- a\n").unwrap_err().to_string().contains("not a map of fields"));
}

#[test]
fn maps_merge_key_by_key() {
    let league = "inner:\n  a: 1\n  b: low\n  deep: { x: 1, y: 2 }\npace: 90\n";
    let event = "name: E\ninner:\n  b: high\n  deep: { z: 3, x: 9 }\n";
    let d: Doc = merged(&[("values.yaml", LEAGUE, league), ("e.yaml", "", event)]).read().unwrap();
    let inner = d.inner.as_ref().unwrap();
    assert_eq!((inner.a, inner.b.as_deref(), d.pace), (Some(1), Some("high"), Some(90.0)));
    // a key keeps the place of its first appearance; new keys follow
    assert_eq!(order(&d), [("x", 9), ("y", 2), ("z", 3)]);
}

#[test]
fn a_list_or_a_plain_value_replaces_whole() {
    let league = "list: [1, 2, 3]\nrows:\n  - a: 1\n  - a: 2\ninner: { a: 1, b: low }\ntext: low\n";
    let event = "name: E\nlist: [9]\nrows:\n  - b: only\ntext: high\n";
    let d: Doc = merged(&[("values.yaml", LEAGUE, league), ("e.yaml", "", event)]).read().unwrap();
    assert_eq!((d.list, d.text.as_deref()), (vec![9], Some("high")));
    assert_eq!(d.rows, [Inner { a: None, b: Some("only".into()), deep: None }]);
    // a null drops the default, a map too; an empty list empties it
    let event = "name: E\ninner: ~\ntext:\nlist: []\n";
    let d: Doc = merged(&[("values.yaml", LEAGUE, league), ("e.yaml", "", event)]).read().unwrap();
    assert_eq!((d.inner, d.text, d.list.len(), d.rows.len()), (None, None, 0, 2));
    // a map replaces a plain value
    let d: Doc = merged(&[("values.yaml", LEAGUE, "inner: ~\n"), ("e.yaml", "", "name: E\ninner: { a: 4 }\n")])
        .read()
        .unwrap();
    assert_eq!(d.inner.unwrap().a, Some(4));
}

#[test]
fn the_page_layer_is_between() {
    let league = "inner: { a: 1, b: league }\npace: 90\nlist: [1]\n";
    let page = "inner: { b: page }\npace: 80\n";
    let layers = [("values.yaml", LEAGUE, league), ("page.yaml", PAGE, page), ("e.yaml", "", "name: E\npace: 70\n")];
    let d: Doc = merged(&layers).read().unwrap();
    let inner = d.inner.unwrap();
    assert_eq!((inner.a, inner.b.as_deref(), d.pace, d.list), (Some(1), Some("page"), Some(70.0), vec![1]));
    let d: Doc = merged(&[layers[0], layers[1], ("e.yaml", "", "name: E\n")]).read().unwrap();
    assert_eq!(d.pace, Some(80.0));
}

#[test]
fn an_error_names_the_layer() {
    let league = "# defaults\ninner:\n  a: many\npace: 90\n";
    let page = "inner:\n  wrong: 1\n";
    let event = "name: E\nlist: [1, x]\n";
    let own = [("e.yaml", "", event)];
    // the file's own value: no layer is named
    let e = merged(&own).read::<Doc>().unwrap_err();
    assert!(e.starts_with("e.yaml:2:11: ") && !e.contains("read for"), "{e}");
    let e = merged(&[("values.yaml", LEAGUE, league), ("e.yaml", "", "name: E\n")]).read::<Doc>().unwrap_err();
    assert!(e.starts_with("values.yaml:3:6: "), "{e}");
    assert!(e.ends_with("(the league's values, read for e.yaml)"), "{e}");
    let e = merged(&[("page.yaml", PAGE, page), ("e.yaml", "", "name: E\n")]).read::<Doc>().unwrap_err();
    assert!(e.starts_with("page.yaml:2:3: ") && e.contains("wrong"), "{e}");
    assert!(e.ends_with("(the page's values, read for e.yaml)"), "{e}");
    // a field no layer has is the file's own error
    let e = merged(&[("values.yaml", LEAGUE, "pace: 90\n"), ("e.yaml", "", "list: [1]\n")]).read::<Doc>().unwrap_err();
    assert_eq!(e, "e.yaml:1:1: missing field `name`");
    // a place in the merged text, by hand
    let m = merged(&[("values.yaml", LEAGUE, "pace: 90\n"), ("e.yaml", "", "name: E\nlist: [1, 2]\n")]);
    assert_eq!(m.text(), "pace: 90\nname: E\nlist:\n  - 1\n  - 2\n");
    assert_eq!(m.place(1, 7), ("values.yaml:1:7".to_string(), LEAGUE));
    assert_eq!(m.place(5, 5), ("e.yaml:2:11".to_string(), ""));
    assert_eq!(m.error(3, 1, "bad"), "e.yaml:2:1: bad");
}

#[test]
fn fields_are_taken_out() {
    let mut t = tree("page.yaml", "version: 1\nname: \"Cups\"\nvalues:\n  pace: 80\n").unwrap();
    assert_eq!(t.find("name"), Some((2, 1)));
    let v = t.take("version").unwrap();
    assert_eq!((v.text(), v.line, v.column), (Some("1"), 1, 10));
    assert!(t.take("version").is_none());
    let values = t.take("values").unwrap().into_tree().unwrap();
    let m = merge(&[Layer { file: "page.yaml", what: PAGE, tree: &values }]);
    assert_eq!((m.text(), m.place(1, 7).0.as_str()), ("pace: 80\n", "page.yaml:4:9"));
    assert!(t.take("name").unwrap().into_tree().is_none());
}
