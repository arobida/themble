use serde_json::Value;
use std::fs;

use std::process::Command;

struct Fixture(tempfile::TempDir);

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = tempfile::Builder::new().prefix(name).tempdir().unwrap();
        fs::create_dir_all(dir.path().join("repo/.git")).unwrap();
        Self(dir)
    }

    fn write(&self, path: &str, source: &str) {
        let path = self.0.path().join("repo").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_themble"));
        cmd.current_dir(self.0.path().join("repo"))
            .env("THEMBLE_CACHE_DIR", self.0.path().join("cache"))
            .env("THEMBLE_CACHE_STATS", "1")
            .args(args);
        cmd
    }
}

fn run(cmd: &mut Command) -> (String, String) {
    let out = cmd.output().unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{cmd:?}: {stderr}");
    (String::from_utf8(out.stdout).unwrap(), stderr)
}

fn counts(stderr: &str, parsed: usize, dense: usize, sparse: usize) {
    for counter in [
        format!("files_parsed={parsed}"),
        format!("dense_docs_encoded={dense}"),
        format!("sparse_docs_encoded={sparse}"),
    ] {
        assert!(
            stderr.split_whitespace().any(|s| s == counter),
            "missing {counter}: {stderr}"
        );
    }
}

#[test]
fn offline_graph_refreshes_unchanged_importers() {
    let repo = Fixture::new("offline");
    repo.write("src/lib.rs", "use crate::widget::Widget;\n");
    let offline = |args: &[&str]| {
        run(repo
            .command(args)
            .env("THEMBLE_MODEL_PATH", "/nonexistent")
            .env("THEMBLE_SPARSE_MODEL_PATH", "/nonexistent"))
    };
    let deps = || offline(&["deps", "src/lib.rs", ".", "--tree"]);
    let (before, log) = deps();
    counts(&log, 1, 0, 0);
    assert!(!before.contains("src/widget.rs"));
    repo.write("src/widget.rs", "pub struct Widget;\nimpl Widget {}\n");
    let (after, log) = deps();
    counts(&log, 1, 0, 0);
    assert!(after.contains("src/widget.rs"), "{after}");
    let (impact, log) = offline(&["impact", "src/widget.rs", ".", "--tree"]);
    counts(&log, 0, 0, 0);
    assert!(impact.contains("src/lib.rs"));
    let (tree, _) = offline(&["tree", ".", "--symbols"]);
    assert_eq!(tree.matches("Widget").count(), 1, "{tree}");
    repo.write(".gitignore", "src/widget.rs\n");
    assert_eq!(deps().0, before);
    repo.write(".gitignore", "");
    assert_eq!(deps().0, after);
    fs::rename(
        repo.0.path().join("repo/src/widget.rs"),
        repo.0.path().join("repo/src/other.rs"),
    )
    .unwrap();
    assert_eq!(deps().0, before);
    fs::remove_file(repo.0.path().join("repo/src/other.rs")).unwrap();
    assert_eq!(deps().0, before);
}

#[test]
#[ignore = "requires the dense and sparse model artifacts"]
fn refresh_matches_cold_search_and_respects_filters() {
    let repo = Fixture::new("search");
    repo.write(
        "src/lib.rs",
        "use crate::widget::Widget;\npub fn find_widget() {}\n",
    );
    repo.write("src/widget.rs", "pub struct Widget;\n");
    repo.write("scripts/widget.py", "def find_widget(): pass\n");
    let search = |extra: &[&str]| {
        let mut cmd = repo.command(&["search", "find_widget", ".", "--json", "-k", "10"]);
        cmd.args(extra);
        cmd
    };
    run(&mut repo.command(&["tree", "."]));
    let (first, log) = run(&mut search(&[]));
    counts(&log, 0, 3, 3);
    let (warm, log) = run(&mut search(&[]));
    counts(&log, 0, 0, 0);
    assert_eq!(first, warm);
    for (args, expected) in [
        (vec!["--lang", "PYTHON"], Some("scripts/widget.py")),
        (vec!["--path-filter", "scripts"], Some("scripts/widget.py")),
        (
            vec!["--lang", "rs", "--path", "src/lib.rs"],
            Some("src/lib.rs"),
        ),
        (vec!["--lang", "rust", "--path", "scripts"], None),
        (vec!["--path", "missing"], None),
    ] {
        let (out, _) = run(&mut search(&args));
        let hits: Vec<Value> = serde_json::from_str(&out).unwrap();
        assert_eq!(
            hits.len(),
            usize::from(expected.is_some()),
            "{args:?}: {out}"
        );
        if let Some(path) = expected {
            assert_eq!(hits[0]["chunk"]["file_path"], path);
        }
    }
    let path = repo.0.path().join("repo/src/lib.rs");
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    repo.write(
        "src/lib.rs",
        "use crate::widget::Widget;\npub fn load_widget() {}\n",
    );
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let (refresh, log) = run(&mut search(&[]));
    counts(&log, 1, 1, 1);
    assert_ne!(first, refresh);
    let (cold, _) = run(search(&[]).env("THEMBLE_CACHE_DIR", repo.0.path().join("cold")));
    assert_eq!(refresh, cold);
}

#[test]
fn concurrent_refresh_and_corrupt_snapshot_recovery() {
    let repo = Fixture::new("concurrent");
    repo.write("widget.rs", "pub fn widget() { /* not_stored_in_cache */ }");
    let tree = || repo.command(&["tree", ".", "--symbols"]);
    let children: Vec<_> = (0..4)
        .map(|_| {
            tree()
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut cold = 0;
    for child in children {
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("widget"));
        cold += usize::from(String::from_utf8_lossy(&out.stderr).contains("files_parsed=1"));
    }
    assert_eq!(cold, 1);
    let manifest = fs::read_dir(repo.0.path().join("cache/index"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_none())
        .unwrap();
    assert!(!String::from_utf8_lossy(&fs::read(&manifest).unwrap()).contains("not_stored_in_cache"));
    fs::write(&manifest, "truncated").unwrap();
    counts(&run(&mut tree()).1, 1, 0, 0);
    counts(&run(&mut tree()).1, 0, 0, 0);
}

#[test]
#[ignore = "requires the dense and sparse model artifacts"]
fn shifted_members_reuse_vectors_and_retain_both_occurrences() {
    let repo = Fixture::new("shift");
    let source = |extra: &str| {
        format!(
        "impl Foo {{\nfn edit() {{ /* {} */{extra} }}\nfn same() {{}}\nfn same() {{}}\nfn last() {{}}\n}}\n", "x".repeat(1600))
    };
    let search = || repo.command(&["search", "same", ".", "--json"]);
    repo.write("src/lib.rs", &source(""));
    let (first, _) = run(&mut search());
    let lines = |out: &str| {
        let hits: Vec<Value> = serde_json::from_str(out).unwrap();
        let mut lines: Vec<_> = hits
            .iter()
            .filter(|h| h["chunk"]["content"].as_str().unwrap().contains("fn same"))
            .map(|h| h["chunk"]["start_line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        lines
    };
    assert_eq!(lines(&first), [3, 4]);
    repo.write("src/lib.rs", &source("\nlet x = 2;"));
    let (shifted, log) = run(&mut search());
    counts(&log, 1, 1, 1);
    assert_eq!(lines(&shifted), [4, 5]);
    repo.write(
        "src/lib.rs",
        &source("\nlet x = 2;").replacen("fn same() {}\n", "", 1),
    );
    let (removed, log) = run(&mut search());
    counts(&log, 1, 0, 0);
    assert_eq!(lines(&removed), [4]);
    let (cold, _) = run(search().env("THEMBLE_CACHE_DIR", repo.0.path().join("isolated")));
    assert_eq!(removed, cold);
}

#[test]
fn tsx_cache_is_distinct_in_both_orders() {
    let source = "export function Card() { return <div>Hello</div>; }\nexport function Footer() { return <footer />; }\n";
    for (first, second) in [("a.ts", "b.tsx"), ("b.tsx", "a.ts")] {
        let repo = Fixture::new("tsx");
        let tree = || run(&mut repo.command(&["tree", ".", "--symbols"]));
        repo.write(first, source);
        counts(&tree().1, 1, 0, 0);
        repo.write(second, source);
        let (cold, log) = tree();
        counts(&log, 1, 0, 0);
        let (warm, log) = tree();
        counts(&log, 0, 0, 0);
        assert_eq!(cold, warm);
        let line = warm.lines().find(|l| l.contains("b.tsx")).unwrap();
        assert!(line.contains("Card") && line.contains("Footer"), "{warm}");
    }
}

#[test]
#[ignore = "requires the dense and sparse model artifacts"]
fn tsx_shares_typescript_filter_and_related_search() {
    let repo = Fixture::new("tsx-related");
    repo.write(
        "a.ts",
        "export const renderCard = (title: string) => title;\n",
    );
    repo.write(
        "b.tsx",
        "export const renderCard = (title: string) => <div>{title}</div>;\n",
    );
    repo.write("c.js", "export const renderCard = title => title;\n");
    let paths = |args: &[&str]| {
        let (out, _) = run(&mut repo.command(args));
        let hits: Vec<Value> = serde_json::from_str(&out).unwrap();
        let mut names = hits
            .iter()
            .map(|hit| hit["chunk"]["file_path"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        names.sort();
        names
    };
    assert_eq!(
        paths(&[
            "search",
            "renderCard",
            ".",
            "--lang",
            "typescript",
            "--json"
        ]),
        ["a.ts", "b.tsx"]
    );
    for (from, to) in [("a.ts", "b.tsx"), ("b.tsx", "a.ts")] {
        assert_eq!(paths(&["find-related", from, "1", ".", "--json"]), [to]);
    }
}

#[test]
#[ignore = "requires the dense and sparse model artifacts"]
fn scope_only_edit_preserves_member_vectors() {
    let repo = Fixture::new("scope");
    let write = |parent: &str| {
        repo.write(
            "lib.rs",
            &format!(
                "impl {parent} {{\nfn needle() {{ /* {} */ }}\n}}\n",
                "β".repeat(900)
            ),
        )
    };
    let search = || run(&mut repo.command(&["search", "needle", ".", "--json"]));
    write("First");
    let (first, _) = search();
    assert!(first.contains("impl First"));
    write("Other");
    let (edited, stats) = search();
    counts(&stats, 1, 1, 1);
    assert!(edited.contains("\"scope\":\"impl Other\""));
    assert!(!edited.contains("First"));
    let (warm, stats) = search();
    counts(&stats, 0, 0, 0);
    assert_eq!(edited, warm);
    fs::remove_dir_all(repo.0.path().join("cache")).unwrap();
    assert_eq!(search().0, edited);
}
