//! `docs/coverage.md`: every matrix cell has one of the four statuses and cites files that exist; every decision
//! record the matrix points at is a file with at least one line of decision.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cited(cell: &str) -> Vec<String> {
    cell.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

#[test]
fn every_cell_has_a_status_and_a_file_that_exists() {
    let text = std::fs::read_to_string(root().join("docs/coverage.md")).unwrap();
    let matrix = text.split("## Matrix").nth(1).expect("a Matrix section");
    let matrix = matrix.split("\n## ").next().unwrap();
    let mut rows = 0;
    for line in matrix.lines().filter(|l| l.starts_with("| **")) {
        rows += 1;
        let cells: Vec<&str> = line.trim_matches('|').split(" | ").collect();
        assert_eq!(cells.len(), 10, "ten columns: {line}");
        for cell in &cells[2..] {
            let cell = cell.trim();
            let status_ok = ["supported ", "missing ", "not started ", "not applicable "]
                .iter()
                .any(|s| cell.starts_with(s));
            assert!(status_ok, "no status in cell `{cell}` of {}", cells[0]);
            let files = cited(cell);
            assert!(
                !files.is_empty(),
                "no file cited in `{cell}` of {}",
                cells[0]
            );
            for f in files {
                assert!(
                    root().join(&f).exists(),
                    "{f} (cited for {}) does not exist",
                    cells[0]
                );
            }
        }
        // the rcasm / rcdis column has the same shape
        assert!(cells[1].trim().starts_with("supported "), "{}", cells[0]);
        for f in cited(cells[1]) {
            assert!(root().join(&f).exists(), "{f} does not exist");
        }
    }
    assert!(rows >= 17, "only {rows} machine rows");
}

#[test]
fn every_decision_record_has_a_decision_and_a_reason() {
    let dir = root().join("docs/decisions");
    let mut n = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let items: Vec<&str> = text.lines().filter(|l| l.starts_with("- **")).collect();
        assert!(!items.is_empty(), "{} has no decision", path.display());
        for item in items {
            assert!(item.contains("Reason:"), "{}: {item}", path.display());
        }
        n += 1;
    }
    assert!(n > 0);
}
