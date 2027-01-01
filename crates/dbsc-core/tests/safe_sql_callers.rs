//! Only the guard may say a statement is safe (ADR 0003 section 3, rule 1). Test fakes live under `tests/`.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn safe_sql_is_made_by_the_guard_and_test_fakes_only() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    rust_files(crates, &mut files);
    assert!(files.len() > 5, "the scan found nothing to scan");

    let others: Vec<_> = files
        .iter()
        .filter(|path| {
            let inside = path.strip_prefix(crates).unwrap();
            let parts: Vec<_> = inside.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
            let allowed = parts[0] == "dbsc-guard"
                || parts.get(1).is_some_and(|p| p == "tests")
                || inside == Path::new("dbsc-core/src/database.rs");
            // Any mention outside those places counts, so a re-export or a function pointer is caught too.
            !allowed && std::fs::read_to_string(path).unwrap().contains("from_guard")
        })
        .collect();
    assert!(others.is_empty(), "SafeSql::from_guard is used outside the guard: {others:?}");

    // Inside the guard, two places make one: `check`, with the printer's text, and the wrapper of ADR 0004, M4, which
    // takes a `SafeSql` and puts column names, quoted by the printer, around its text.
    let mut guard = Vec::new();
    rust_files(&crates.join("dbsc-guard/src"), &mut guard);
    let mut uses: Vec<_> = guard
        .iter()
        .flat_map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            std::fs::read_to_string(path)
                .unwrap()
                .lines()
                .filter(|l| l.contains("from_guard"))
                .map(|l| (name.clone(), l.trim().to_string()))
                .collect::<Vec<_>>()
        })
        .collect();
    uses.sort();
    let expected = [
        ("lib.rs", "Ok(Ok((printed, tables))) => Ok(SafeSql::from_guard(printed, tables)),"),
        ("lib.rs", "SafeSql::from_guard(print::wrap(sql.as_str(), columns), sql.tables().to_vec())"),
    ];
    assert_eq!(uses, expected.map(|(file, line)| (file.to_string(), line.to_string())));
}
