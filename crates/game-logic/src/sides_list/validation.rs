//! SidesList invariant repair based on the pinned upstream validateSides implementation.

use std::collections::BTreeSet;

use sage_core::{AsciiString, NameKey, UnicodeString};

use crate::dict::Dict;

use super::{SidesList, SidesListError, SidesListKeys};

impl SidesList {
    /// Repairs neutral-side, default-team, ally/enemy, and team-owner invariants.
    ///
    /// This follows SidesList::validateSides: ensure a neutral player exists; ensure every
    /// player has a singleton team named team + playerName; remove self/unknown allies and enemies;
    /// remove teams whose names collide with player names; and reparent teams with invalid owners
    /// to neutral. Returns whether any data was changed.
    ///
    /// # Errors
    ///
    /// Returns SidesListError when a required dictionary mutation uses an invalid key.
    pub fn validate_sides(
        &mut self,
        keys: SidesListKeys,
    ) -> Result<bool, SidesListError> {
        let mut modified = false;
        let has_neutral = self.sides.iter().any(|side| {
            side.dict
                .get_ascii_string(keys.player_name)
                .to_string()
                .is_empty()
        });
        if !has_neutral {
            self.add_player_by_template("", &UnicodeString::from("Neutral"), keys)?;
            modified = true;
        }

        for side_index in 0..self.sides.len() {
            let player_name = self.sides[side_index]
                .dict
                .get_ascii_string(keys.player_name)
                .to_string();
            let default_team_name = format!("team{player_name}");
            if let Some(team_index) =
                self.find_team_index(&default_team_name, keys.team_name)
            {
                let team = &mut self.teams[team_index].dict;
                if team.get_ascii_string(keys.team_owner).to_string() != player_name {
                    team.set_ascii_string(
                        keys.team_owner,
                        AsciiString::from(player_name.as_str()),
                    )?;
                    modified = true;
                }
                if !team.get_bool(keys.team_is_singleton) {
                    team.set_bool(keys.team_is_singleton, true)?;
                    modified = true;
                }
            } else {
                let mut team = Dict::new();
                team.set_ascii_string(
                    keys.team_name,
                    AsciiString::from(default_team_name.as_str()),
                )?;
                team.set_ascii_string(
                    keys.team_owner,
                    AsciiString::from(player_name.as_str()),
                )?;
                team.set_bool(keys.team_is_singleton, true)?;
                self.add_team(&team);
                modified = true;
            }

            for key in [keys.player_allies, keys.player_enemies] {
                let original = self.sides[side_index]
                    .dict
                    .get_ascii_string(key)
                    .to_string();
                let filtered = self.valid_player_name_list(
                    &player_name,
                    &original,
                    keys.player_name,
                );
                if filtered != original {
                    self.sides[side_index]
                        .dict
                        .set_ascii_string(key, AsciiString::from(filtered.as_str()))?;
                    modified = true;
                }
            }
        }

        let player_names = self
            .sides
            .iter()
            .map(|side| side.dict.get_ascii_string(keys.player_name).to_string())
            .collect::<BTreeSet<_>>();

        let mut team_index = 0;
        while team_index < self.teams.len() {
            let team_name = self.teams[team_index]
                .dict
                .get_ascii_string(keys.team_name)
                .to_string();
            if player_names.contains(&team_name) {
                self.teams.remove(team_index);
                modified = true;
            } else {
                team_index += 1;
            }
        }

        for team in &mut self.teams {
            let team_name = team.dict.get_ascii_string(keys.team_name).to_string();
            let owner = team.dict.get_ascii_string(keys.team_owner).to_string();
            if !player_names.contains(&owner) || owner == team_name {
                team.dict
                    .set_ascii_string(keys.team_owner, AsciiString::from(""))?;
                modified = true;
            }
        }

        Ok(modified)
    }

    fn valid_player_name_list(
        &self,
        owner: &str,
        values: &str,
        player_name_key: NameKey,
    ) -> String {
        let player_names = self
            .sides
            .iter()
            .map(|side| side.dict.get_ascii_string(player_name_key).to_string())
            .collect::<BTreeSet<_>>();
        values
            .split_whitespace()
            .filter(|name| *name != owner && player_names.contains(*name))
            .collect::<Vec<_>>()
            .join(" ")
    }
}
