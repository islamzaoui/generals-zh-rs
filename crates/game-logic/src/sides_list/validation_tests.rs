use sage_core::{AsciiString, NameKey};

use crate::dict::Dict;

use super::super::{SidesList, SidesListKeys};

fn keys() -> SidesListKeys {
    SidesListKeys {
        player_name: NameKey(1),
        player_is_human: NameKey(2),
        player_display_name: NameKey(3),
        player_faction: NameKey(4),
        player_allies: NameKey(5),
        player_enemies: NameKey(6),
        team_name: NameKey(7),
        team_owner: NameKey(8),
        team_is_singleton: NameKey(9),
    }
}

fn side(name: &str, allies: &str, enemies: &str, keys: SidesListKeys) -> Dict {
    let mut dict = Dict::new();
    dict.set_ascii_string(keys.player_name, AsciiString::from(name))
        .unwrap();
    dict.set_ascii_string(keys.player_allies, AsciiString::from(allies))
        .unwrap();
    dict.set_ascii_string(keys.player_enemies, AsciiString::from(enemies))
        .unwrap();
    dict
}

fn team(name: &str, owner: &str, singleton: bool, keys: SidesListKeys) -> Dict {
    let mut dict = Dict::new();
    dict.set_ascii_string(keys.team_name, AsciiString::from(name))
        .unwrap();
    dict.set_ascii_string(keys.team_owner, AsciiString::from(owner))
        .unwrap();
    dict.set_bool(keys.team_is_singleton, singleton).unwrap();
    dict
}

#[test]
fn validation_adds_neutral_side_and_default_singleton_teams() {
    let keys = keys();
    let mut sides = SidesList::new();
    sides
        .add_side(&side("PlyrAmerica", "", "", keys))
        .unwrap();

    assert!(sides.validate_sides(keys).unwrap());
    assert_eq!(sides.sides().len(), 2);
    assert_eq!(
        sides
            .sides()
            .iter()
            .map(|side| side.dict().get_ascii_string(keys.player_name).to_string())
            .collect::<Vec<_>>(),
        ["PlyrAmerica".to_owned(), String::new()]
    );
    assert_eq!(sides.teams().len(), 2);
    for player_name in ["PlyrAmerica", ""] {
        let team_name = format!("team{player_name}");
        let index = sides.find_team_index(&team_name, keys.team_name).unwrap();
        let team = sides.teams()[index].dict();
        assert_eq!(
            team.get_ascii_string(keys.team_owner).to_string(),
            player_name
        );
        assert!(team.get_bool(keys.team_is_singleton));
    }
    assert!(!sides.validate_sides(keys).unwrap());
}

#[test]
fn validation_repairs_allies_enemies_default_teams_and_invalid_team_owners() {
    let keys = keys();
    let mut sides = SidesList::new();
    sides
        .add_side(&side(
            "Alice",
            "Alice Bob Missing",
            "Ghost Bob",
            keys,
        ))
        .unwrap();
    sides.add_side(&side("Bob", "", "", keys)).unwrap();

    sides
        .add_team(&team("teamAlice", "WrongOwner", false, keys));
    sides.add_team(&team("Bob", "Alice", true, keys));
    sides.add_team(&team("orphan", "Ghost", false, keys));

    assert!(sides.validate_sides(keys).unwrap());
    let alice = sides.find_side_index("Alice", keys.player_name).unwrap();
    assert_eq!(
        sides.sides()[alice]
            .dict()
            .get_ascii_string(keys.player_allies)
            .to_string(),
        "Bob"
    );
    assert_eq!(
        sides.sides()[alice]
            .dict()
            .get_ascii_string(keys.player_enemies)
            .to_string(),
        "Bob"
    );

    assert!(sides.find_team_index("Bob", keys.team_name).is_none());
    let default_team = sides.find_team_index("teamAlice", keys.team_name).unwrap();
    assert_eq!(
        sides.teams()[default_team]
            .dict()
            .get_ascii_string(keys.team_owner)
            .to_string(),
        "Alice"
    );
    assert!(sides.teams()[default_team]
        .dict()
        .get_bool(keys.team_is_singleton));
    let orphan = sides.find_team_index("orphan", keys.team_name).unwrap();
    assert_eq!(
        sides.teams()[orphan]
            .dict()
            .get_ascii_string(keys.team_owner)
            .to_string(),
        ""
    );
    assert!(sides.find_team_index("teamBob", keys.team_name).is_some());
    assert!(sides.find_team_index("team", keys.team_name).is_some());
}
