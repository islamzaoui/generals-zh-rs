//! Checks the `GameData` schema table against the active upstream field names.
//!
//! The fixture lists every `GameData` name that is live (not commented out) in
//! `GeneralsMD/Code/GameEngine/Source/Common/GlobalData.cpp` at the pinned
//! revision `1f876ba4bf6e582a6d50e37b6ebc715f2a573137`.

use std::collections::BTreeSet;

use sage_ini::schema::SchemaRegistry;

const ACTIVE_UPSTREAM_FIELDS: &str = include_str!("fixtures/game-data-active-fields.txt");

fn active_upstream_fields() -> BTreeSet<&'static str> {
    ACTIVE_UPSTREAM_FIELDS
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect()
}

#[test]
fn game_data_schema_matches_active_upstream_field_names() {
    let registry = SchemaRegistry::default();
    let schema = registry
        .schema("GameData")
        .expect("GameData block is registered");
    let table: BTreeSet<&str> = schema.fields.iter().map(|field| field.token).collect();

    let expected = active_upstream_fields();
    assert_eq!(expected.len(), 382, "fixture size drifted from upstream");
    assert_eq!(
        table.len(),
        schema.fields.len(),
        "GameData table has duplicate tokens"
    );
    let missing: Vec<_> = expected.difference(&table).copied().collect();
    let extra: Vec<_> = table.difference(&expected).copied().collect();
    assert!(missing.is_empty(), "missing upstream fields: {missing:?}");
    assert!(extra.is_empty(), "fields not active upstream: {extra:?}");
}

#[test]
fn commented_out_upstream_fields_are_not_registered() {
    let registry = SchemaRegistry::default();
    let schema = registry
        .schema("GameData")
        .expect("GameData block is registered");
    for commented in ["DoubleClickTimeMS", "HealthBonus_Regular"] {
        assert!(
            schema.fields.iter().all(|field| field.token != commented),
            "{commented} is commented out upstream and must not be registered"
        );
    }
}
