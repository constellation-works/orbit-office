use crate::environment::{CHILD_SETTINGS, ENV_VARS, ORBIT_BIN, env_table};

#[test]
fn each_read_is_declared_once_and_the_table_follows_the_list() {
    let mut seen = std::collections::BTreeSet::new();
    for var in ENV_VARS {
        assert!(
            seen.insert(var.name()),
            "duplicate declaration {}",
            var.name()
        );
        assert!(!var.meaning().is_empty(), "{}", var.name());
    }
    for var in CHILD_SETTINGS {
        assert!(
            seen.insert(var.name()),
            "child setting redeclares {}",
            var.name()
        );
    }

    let table = env_table();
    let mut lines = table.lines();
    assert_eq!(
        lines.next(),
        Some("| Variable | Meaning | Default | Flag |")
    );
    assert_eq!(lines.next(), Some("|---|---|---|---|"));
    let rows: Vec<_> = lines.collect();
    assert_eq!(rows.len(), ENV_VARS.len());
    for (var, row) in ENV_VARS.iter().zip(rows) {
        let default = var.default().unwrap_or("—");
        let flag = var
            .flag()
            .map_or("—".to_owned(), |flag| format!("`{flag}`"));
        assert_eq!(
            row,
            format!(
                "| `{}` | {} | {default} | {flag} |",
                var.name(),
                var.meaning()
            )
        );
    }
    assert!(table.contains("`orbit` on `PATH`"), "{table}");
    assert_eq!(ORBIT_BIN.flag(), None);
    for var in CHILD_SETTINGS {
        assert!(
            !table.contains(&format!("`{}`", var.name())),
            "usage table advertises {}",
            var.name()
        );
    }
}
