//! §19.4's ten items, mapped (`PHASE-8.6.7.4`). The adapter-boundary page's
//! table *What §19.4 asks, item by item* names each item by the fixture
//! corpus's key and lists the kit's checks that cover it. This holds the table
//! to both vocabularies: every one of the ten keys appears in exactly one row,
//! every check the table names is one the kit runs, and every check the kit
//! runs is named somewhere — so neither the table nor the code can gain or lose
//! an item, or a check, without this failing.

use std::collections::BTreeSet;

use reasonbraid_adapter::fixtures::CONFORMANCE_ITEMS;
use reasonbraid_adapter::INVARIANTS;

const PAGE: &str = include_str!("../../../docs/book/src/adapter-boundary.md");
const HEADING: &str = "### What §19.4 asks, item by item";

/// The table's body rows: `(item key, kit checks)`.
fn rows() -> Vec<(String, Vec<String>)> {
    let section = PAGE
        .split(HEADING)
        .nth(1)
        .expect("the adapter-boundary page maps §19.4");
    section
        .lines()
        .skip_while(|line| !line.starts_with("| §19.4 item"))
        .skip(2) // the header and its separator
        .take_while(|line| line.starts_with('|'))
        .map(|line| {
            let cells: Vec<&str> = line.split(" | ").collect();
            let key = cells[0]
                .rsplit("(`")
                .next()
                .and_then(|rest| rest.split("`)").next())
                .unwrap_or_else(|| panic!("a row names its item key: {line}"))
                .to_string();
            let checks = cells[1]
                .split('`')
                .skip(1)
                .step_by(2)
                .map(str::to_string)
                .collect();
            (key, checks)
        })
        .collect()
}

#[test]
fn every_item_is_one_row_and_every_check_is_the_kits() {
    let rows = rows();
    let keys: Vec<&str> = rows.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(
        keys.iter().copied().collect::<BTreeSet<_>>(),
        CONFORMANCE_ITEMS.iter().copied().collect::<BTreeSet<_>>(),
        "the table's items are the corpus's ten"
    );
    assert_eq!(keys.len(), CONFORMANCE_ITEMS.len(), "no item has two rows");

    let named: BTreeSet<&str> = rows
        .iter()
        .flat_map(|(_, checks)| checks.iter().map(String::as_str))
        .collect();
    let kit: BTreeSet<&str> = INVARIANTS.iter().copied().collect();
    assert_eq!(
        named, kit,
        "the table names exactly the kit's checks, each in some row"
    );
}
