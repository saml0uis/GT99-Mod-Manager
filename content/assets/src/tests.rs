use super::*;

const LAYOUT_TEXT: &str = "{ \"pages\": [] }\n";

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("assets-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A small PNG of `color` (RGB, RGBA or grayscale), 2 x 1.
fn picture(path: &Path, color: png::ColorType) {
    let f = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), 2, 1);
    e.set_color(color);
    e.set_depth(png::BitDepth::Eight);
    let n = match color {
        png::ColorType::Rgba => 8,
        png::ColorType::Rgb => 6,
        _ => 2,
    };
    let data: Vec<u8> = (1..=n).collect();
    e.write_header().unwrap().write_image_data(&data).unwrap();
}

/// An assets folder with the layout, `images` and the repository's `insert/`.
fn folder(root: &Path, images: &[&str]) -> PathBuf {
    let a = root.join("assets");
    std::fs::create_dir_all(a.join("menu")).unwrap();
    std::fs::create_dir_all(a.join(insert::FOLDER)).unwrap();
    for f in insert::FILES {
        std::fs::copy(repository().join(insert::FOLDER).join(f), a.join(insert::FOLDER).join(f)).unwrap();
    }
    std::fs::write(a.join(LAYOUT), LAYOUT_TEXT).unwrap();
    std::fs::write(a.join(README), "about\n").unwrap();
    if !images.is_empty() {
        std::fs::create_dir_all(a.join("images")).unwrap();
    }
    for i in images {
        picture(&a.join("images").join(format!("{i}.png")), png::ColorType::Rgba);
    }
    a
}

fn bytes(content: &Path) -> Vec<Vec<u8>> {
    [game::FILE, "index.ovi"].iter().map(|f| std::fs::read(content.join("game").join(f)).unwrap()).collect()
}

/// The repository's own assets folder builds, and the layout reads back as the file is.
#[test]
fn the_repositorys_assets_build() {
    let root = scratch("repo");
    let assets = repository();
    let b = build(&root.join("content"), &assets, &[]).unwrap();
    let back = game::read(&b.dir).unwrap();
    assert_eq!(back.layout, std::fs::read_to_string(assets.join(LAYOUT)).unwrap());
    let d = game::decided(&b.dir).unwrap();
    assert!(d.makers.makers.len() > 90 && d.titles.len() == 3 && !d.editions.facts.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// The same input gives the same bytes; the given pictures come first in their order, then images/ by name; the
/// volume is what `ovol::io::game::write` gives for the same layout and pictures.
#[test]
fn same_input_same_bytes() {
    let root = scratch("same");
    let a = folder(&root, &["b-own", "a-own"]);
    let extra = [root.join("zz-bg.png"), root.join("title.png")];
    picture(&extra[0], png::ColorType::Rgb);
    picture(&extra[1], png::ColorType::Rgba);
    let one = build(&root.join("one"), &a, &extra).unwrap();
    build(&root.join("two"), &a, &extra).unwrap();
    assert_eq!(bytes(&root.join("one")), bytes(&root.join("two")));
    let names: Vec<&str> = one.pictures.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(names, ["zz-bg", "title", "a-own", "b-own"]);
    let g = gather(&a, &extra).unwrap();
    assert_eq!(g.pictures[0].rgba, [1, 2, 3, 255, 4, 5, 6, 255], "RGB gets an opaque alpha");
    game::write(&root.join("direct"), &g.layout, &g.pictures, &g.decided, &g.program).unwrap();
    assert_eq!(bytes(&root.join("one")), bytes(&root.join("direct")));
    let _ = std::fs::remove_dir_all(&root);
}

/// Unknown files, a layout that does not parse, a missing layout, a gray picture, two of one name, an unknown or
/// missing insert file and one that does not read: errors.
#[test]
fn what_it_refuses() {
    let root = scratch("refuse");
    let fails = |what: &str, change: &dyn Fn(&Path)| {
        let r = root.join(what);
        let a = folder(&r, &["own"]);
        change(&a);
        assert!(build(&r.join("content"), &a, &[]).is_err(), "{what}");
        assert!(!r.join("content/game").exists(), "{what}: nothing written");
    };
    fails("unknown-top", &|a| std::fs::write(a.join("notes.txt"), "x").unwrap());
    fails("unknown-folder", &|a| std::fs::create_dir_all(a.join("cars")).unwrap());
    fails("leagues-alone", &|a| std::fs::create_dir_all(a.join("leagues")).unwrap());
    fails("unknown-menu", &|a| std::fs::write(a.join("menu/other.json"), "{}").unwrap());
    fails("not-png", &|a| std::fs::write(a.join("images/own.txt"), "x").unwrap());
    fails("bad-json", &|a| std::fs::write(a.join(LAYOUT), "{ pages").unwrap());
    fails("no-layout", &|a| std::fs::remove_file(a.join(LAYOUT)).unwrap());
    fails("gray", &|a| picture(&a.join("images/gray.png"), png::ColorType::Grayscale));
    fails("unknown-insert", &|a| std::fs::write(a.join("insert/gt1.yaml"), "version: 1\n").unwrap());
    fails("no-insert", &|a| std::fs::remove_dir_all(a.join("insert")).unwrap());
    fails("no-gt3", &|a| std::fs::remove_file(a.join("insert/gt3.yaml")).unwrap());
    fails("bad-insert", &|a| std::fs::write(a.join("insert/gt2.yaml"), "version: 1\nlayouts: {}\n").unwrap());
    let r = root.join("twice");
    let a = folder(&r, &["own"]);
    picture(&r.join("own.png"), png::ColorType::Rgb);
    assert!(build(&r.join("content"), &a, &[r.join("own.png")]).is_err(), "two named own");
    let _ = std::fs::remove_dir_all(&root);
}
