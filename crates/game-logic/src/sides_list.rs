//! Map side and team dictionaries used to initialize runtime players.
//!
//! Ported from: Core/GameEngine/Source/GameLogic/Map/SidesList.cpp and
//! Core/GameEngine/Include/GameLogic/SidesList.h (`SidesInfo`, `TeamsInfo`,
//! `SidesList::addPlayerByTemplate`, `SidesList::prepareForMP_or_Skirmish`,
//! `SidesList::addSide`, `SidesList::addTeam`, and removal operations).
//! The fixed side capacity is `MAX_PLAYER_COUNT` from
//! Core/GameEngine/Include/Common/GameCommon.h.
//!
//! This slice preserves the upstream dictionary model, skirmish snapshot/prune ordering, and
//! core validateSides dictionary repairs. Build-list/script attachments, script-file loading,
//! and Xfer serialization remain separate ports.

use sage_core::{AsciiString, NameKey, UnicodeString};

mod validation;
#[cfg(test)]
mod validation_tests;

use crate::dict::{Dict, DictError};
use crate::player::MAX_PLAYER_COUNT;

/// Name keys required by the `SidesList` operations in this module.
///
/// The engine's name-key registry supplies these values after its key-name table is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidesListKeys {
    /// Dictionary key for the player name.
    pub player_name: NameKey,
    /// Dictionary key indicating whether the player is human-controlled.
    pub player_is_human: NameKey,
    /// Dictionary key for the translated player display name.
    pub player_display_name: NameKey,
    /// Dictionary key for the `PlayerTemplate` name.
    pub player_faction: NameKey,
    /// Dictionary key containing player allies.
    pub player_allies: NameKey,
    /// Dictionary key containing player enemies.
    pub player_enemies: NameKey,
    /// Dictionary key for team name.
    pub team_name: NameKey,
    /// Dictionary key for team owner.
    pub team_owner: NameKey,
    /// Dictionary key indicating a singleton/default team.
    pub team_is_singleton: NameKey,
}

/// One map side, represented by its upstream Dict property bag.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SideInfo {
    dict: Dict,
}

impl SideInfo {
    /// Wraps a copied side dictionary.
    #[must_use]
    pub fn new(dict: Dict) -> Self {
        Self { dict }
    }

    /// Returns the side's dictionary.
    #[must_use]
    pub const fn dict(&self) -> &Dict {
        &self.dict
    }

    /// Mutably returns the side's dictionary.
    pub fn dict_mut(&mut self) -> &mut Dict {
        &mut self.dict
    }
}

/// One map team, represented by its upstream Dict property bag.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TeamInfo {
    dict: Dict,
}

impl TeamInfo {
    /// Wraps a copied team dictionary.
    #[must_use]
    pub fn new(dict: Dict) -> Self {
        Self { dict }
    }

    /// Returns the team's dictionary.
    #[must_use]
    pub const fn dict(&self) -> &Dict {
        &self.dict
    }

    /// Mutably returns the team's dictionary.
    pub fn dict_mut(&mut self) -> &mut Dict {
        &mut self.dict
    }
}

/// Failure while adding a side or constructing its player/team dictionaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SidesListError {
    /// The map declared more sides than the upstream fixed capacity.
    #[error("map has more than {MAX_PLAYER_COUNT} sides")]
    TooManySides,
    /// A dictionary key was invalid or the dictionary exceeded its capacity.
    #[error(transparent)]
    Dict(#[from] DictError),
}

/// Map-side and team records, including the derived skirmish snapshots.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SidesList {
    sides: Vec<SideInfo>,
    skirmish_sides: Vec<SideInfo>,
    teams: Vec<TeamInfo>,
    skirmish_teams: Vec<TeamInfo>,
}

impl SidesList {
    /// Creates an empty sides/teams collection.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the active map sides in map declaration order.
    #[must_use]
    pub fn sides(&self) -> &[SideInfo] {
        &self.sides
    }

    /// Returns the side snapshot used by skirmish setup.
    #[must_use]
    pub fn skirmish_sides(&self) -> &[SideInfo] {
        &self.skirmish_sides
    }

    /// Returns active map teams in declaration order.
    #[must_use]
    pub fn teams(&self) -> &[TeamInfo] {
        &self.teams
    }

    /// Returns the team snapshot used by skirmish setup.
    #[must_use]
    pub fn skirmish_teams(&self) -> &[TeamInfo] {
        &self.skirmish_teams
    }

    /// Copies a side dictionary into the active side list.
    ///
    /// # Errors
    ///
    /// Returns `TooManySides` after the fixed `MAX_PLAYER_COUNT` capacity has been reached.
    pub fn add_side(&mut self, dict: &Dict) -> Result<usize, SidesListError> {
        if self.sides.len() >= MAX_PLAYER_COUNT {
            return Err(SidesListError::TooManySides);
        }
        let index = self.sides.len();
        self.sides.push(SideInfo::new(dict.clone()));
        Ok(index)
    }

    /// Copies a team dictionary into the active team list.
    pub fn add_team(&mut self, dict: &Dict) -> usize {
        let index = self.teams.len();
        self.teams.push(TeamInfo::new(dict.clone()));
        index
    }

    /// Copies a team dictionary into the skirmish team list.
    pub fn add_skirmish_team(&mut self, dict: &Dict) -> usize {
        let index = self.skirmish_teams.len();
        self.skirmish_teams.push(TeamInfo::new(dict.clone()));
        index
    }

    /// Removes a side and shifts later map-side indices down by one.
    ///
    /// Upstream refuses to remove an invalid index or the final remaining side.
    pub fn remove_side(&mut self, index: usize) -> bool {
        if index >= self.sides.len() || self.sides.len() <= 1 {
            return false;
        }
        self.sides.remove(index);
        true
    }

    /// Removes a team by index, returning whether a team was present.
    pub fn remove_team(&mut self, index: usize) -> bool {
        if index >= self.teams.len() {
            return false;
        }
        self.teams.remove(index);
        true
    }

    /// Finds a map-side index by its player-name dictionary key.
    #[must_use]
    pub fn find_side_index(&self, name: &str, player_name_key: NameKey) -> Option<usize> {
        self.sides
            .iter()
            .position(|side| side.dict.get_ascii_string(player_name_key).to_string() == name)
    }

    /// Finds a skirmish-side index by its player-name dictionary key.
    #[must_use]
    pub fn find_skirmish_side_index(&self, name: &str, player_name_key: NameKey) -> Option<usize> {
        self.skirmish_sides
            .iter()
            .position(|side| side.dict.get_ascii_string(player_name_key).to_string() == name)
    }

    /// Finds a team index by its team-name dictionary key.
    #[must_use]
    pub fn find_team_index(&self, name: &str, team_name_key: NameKey) -> Option<usize> {
        self.teams
            .iter()
            .position(|team| team.dict.get_ascii_string(team_name_key).to_string() == name)
    }

    /// Creates the map side and default singleton team for a `PlayerTemplate` name.
    ///
    /// The caller supplies the already translated player display name, because localization is
    /// owned by the game text subsystem. Empty template names create the neutral player; faction
    /// names have the `Faction` prefix removed from their runtime player name. `FactionCivilian` is
    /// treated as non-human, matching `SidesList::addPlayerByTemplate`.
    ///
    /// # Errors
    ///
    /// Returns `TooManySides` when no additional player side fits, or `Dict` when a name key is invalid.
    pub fn add_player_by_template(
        &mut self,
        template_name: &str,
        translated_display_name: &UnicodeString,
        keys: SidesListKeys,
    ) -> Result<(usize, usize), SidesListError> {
        let (player_name, display_name, is_human) = if template_name.is_empty() {
            (String::new(), UnicodeString::from("Neutral"), false)
        } else {
            let suffix = template_name
                .strip_prefix("Faction")
                .unwrap_or(template_name);
            let player_name = format!("Plyr{suffix}");
            let is_human = player_name != "PlyrCivilian";
            (player_name, translated_display_name.clone(), is_human)
        };

        let mut side = Dict::new();
        side.set_ascii_string(keys.player_name, AsciiString::from(player_name.as_str()))?;
        side.set_bool(keys.player_is_human, is_human)?;
        side.set_unicode_string(keys.player_display_name, display_name)?;
        side.set_ascii_string(keys.player_faction, AsciiString::from(template_name))?;
        side.set_ascii_string(keys.player_allies, AsciiString::from(""))?;
        side.set_ascii_string(keys.player_enemies, AsciiString::from(""))?;
        let team_name = format!("team{player_name}");
        let mut team = Dict::new();
        team.set_ascii_string(keys.team_name, AsciiString::from(team_name.as_str()))?;
        team.set_ascii_string(keys.team_owner, AsciiString::from(player_name.as_str()))?;
        team.set_bool(keys.team_is_singleton, true)?;

        // Build both dictionaries before mutating the list, so invalid team keys cannot leave a
        // side record without its required default team.
        let side_index = self.add_side(&side)?;
        let team_index = self.add_team(&team);

        Ok((side_index, team_index))
    }

    /// Prepares multiplayer/skirmish state from the current map sides and teams.
    ///
    /// Upstream snapshots all teams and sides, clears the active team list, then removes
    /// non-civilian sides from the active list until only one remains. The skirmish snapshot
    /// retains the original complete side list. External skirmish script-file loading and
    /// `ScriptList` attachment are deliberately not performed here.
    pub fn prepare_for_mp_or_skirmish(&mut self, player_faction_key: NameKey) {
        self.skirmish_teams.clone_from(&self.teams);
        self.teams.clear();

        self.skirmish_sides.clone_from(&self.sides);
        let mut index = 0;
        while index < self.sides.len() {
            let faction = self.sides[index]
                .dict
                .get_ascii_string(player_faction_key)
                .to_string();
            if faction == "FactionCivilian" {
                index += 1;
                continue;
            }
            if self.sides.len() == 1 {
                break;
            }
            self.sides.remove(index);
        }
    }

    /// Clears active and skirmish sides and teams.
    pub fn clear(&mut self) {
        self.sides.clear();
        self.skirmish_sides.clear();
        self.teams.clear();
        self.skirmish_teams.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn side(faction: &str, name: &str) -> Dict {
        let mut dict = Dict::new();
        dict.set_ascii_string(NameKey(1), AsciiString::from(name))
            .unwrap();
        dict.set_ascii_string(NameKey(4), AsciiString::from(faction))
            .unwrap();
        dict
    }

    #[test]
    fn add_player_by_template_creates_side_and_default_singleton_team() {
        let mut sides = SidesList::new();
        let keys = keys();
        let (side_index, team_index) = sides
            .add_player_by_template("FactionAmerica", &UnicodeString::from("America"), keys)
            .unwrap();
        assert_eq!(side_index, 0);
        assert_eq!(team_index, 0);
        let side = sides.sides()[0].dict();
        assert_eq!(
            side.get_ascii_string(keys.player_name).to_string(),
            "PlyrAmerica"
        );
        assert!(side.get_bool(keys.player_is_human));
        assert_eq!(
            side.get_unicode_string(keys.player_display_name)
                .to_string(),
            "America"
        );
        assert_eq!(
            side.get_ascii_string(keys.player_faction).to_string(),
            "FactionAmerica"
        );
        assert_eq!(
            sides.teams()[0]
                .dict()
                .get_ascii_string(keys.team_name)
                .to_string(),
            "teamPlyrAmerica"
        );
        assert!(sides.teams()[0].dict().get_bool(keys.team_is_singleton));
    }

    #[test]
    fn neutral_and_civilian_players_are_not_marked_human() {
        let mut sides = SidesList::new();
        let keys = keys();
        sides
            .add_player_by_template("", &UnicodeString::new(), keys)
            .unwrap();
        sides
            .add_player_by_template("FactionCivilian", &UnicodeString::from("Civilian"), keys)
            .unwrap();
        assert_eq!(
            sides.sides()[0]
                .dict()
                .get_ascii_string(keys.player_name)
                .to_string(),
            ""
        );
        assert!(!sides.sides()[0].dict().get_bool(keys.player_is_human));
        assert_eq!(
            sides.sides()[0]
                .dict()
                .get_unicode_string(keys.player_display_name)
                .to_string(),
            "Neutral"
        );
        assert!(!sides.sides()[1].dict().get_bool(keys.player_is_human));
    }

    #[test]
    fn removes_shift_indices_and_never_remove_the_last_side() {
        let mut sides = SidesList::new();
        sides.add_side(&side("FactionAmerica", "America")).unwrap();
        sides.add_side(&side("FactionChina", "China")).unwrap();
        assert!(sides.remove_side(0));
        assert_eq!(
            sides.sides()[0]
                .dict()
                .get_ascii_string(NameKey(1))
                .to_string(),
            "China"
        );
        assert!(!sides.remove_side(0));
        assert!(!sides.remove_side(4));
    }

    #[test]
    fn invalid_default_team_key_does_not_leave_a_side_without_its_team() {
        let mut sides = SidesList::new();
        let mut invalid_keys = keys();
        invalid_keys.team_name = NameKey::INVALID;
        let result = sides.add_player_by_template(
            "FactionAmerica",
            &UnicodeString::from("America"),
            invalid_keys,
        );
        assert_eq!(result, Err(SidesListError::Dict(DictError::InvalidKey)));
        assert_eq!(sides.sides(), []);
        assert_eq!(sides.teams(), []);
    }

    #[test]
    fn prepare_for_skirmish_snapshots_then_prunes_non_civilian_sides() {
        let mut sides = SidesList::new();
        sides.add_side(&side("FactionAmerica", "America")).unwrap();
        sides
            .add_side(&side("FactionCivilian", "Civilian"))
            .unwrap();
        sides.add_side(&side("FactionChina", "China")).unwrap();
        let keys = keys();
        sides.add_team(&side("Team", "teamAmerica"));
        sides.prepare_for_mp_or_skirmish(keys.player_faction);
        assert_eq!(sides.skirmish_sides().len(), 3);
        assert_eq!(sides.sides().len(), 1);
        assert_eq!(
            sides.sides()[0]
                .dict()
                .get_ascii_string(keys.player_name)
                .to_string(),
            "Civilian"
        );
        assert_eq!(sides.skirmish_teams().len(), 1);
        assert_eq!(sides.teams(), []);
    }

    #[test]
    fn sides_are_capped_at_the_upstream_player_count() {
        let mut sides = SidesList::new();
        let dict = side("Faction", "Player");
        for _ in 0..MAX_PLAYER_COUNT {
            sides.add_side(&dict).unwrap();
        }
        assert_eq!(sides.add_side(&dict), Err(SidesListError::TooManySides));
    }
}
