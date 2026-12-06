//! Runtime player identity initialized from a PlayerTemplate.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Source/Common/RTS/Player.cpp
//! (Player::Player, Player::init) and
//! GeneralsMD/Code/GameEngine/Include/Common/Player.h.
//! The fixed slot capacity comes from Core/GameEngine/Include/Common/GameCommon.h.
//!
//! This module deliberately contains only the initialization state needed to establish player
//! identity. Player money/color, relationships, teams, AI, object ownership, and module state are
//! separate ports; this type does not claim to replace the complete upstream Player class.

use crate::ini::tables::player_template::PlayerTemplateRecord;

/// Maximum number of runtime player slots (upstream MAX_PLAYER_COUNT).
pub const MAX_PLAYER_COUNT: usize = 16;

/// A validated zero-based player slot index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerIndex(u8);

impl PlayerIndex {
    /// Creates a player index when it is within the fixed runtime slot range.
    #[must_use]
    pub fn new(index: usize) -> Option<Self> {
        if index < MAX_PLAYER_COUNT {
            u8::try_from(index).ok().map(Self)
        } else {
            None
        }
    }

    /// Returns the zero-based slot number.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0 as usize
    }
}

/// Player control type during initialization.
///
/// Upstream Player::init initially sets new players to PLAYER_COMPUTER; lobby/game setup may
/// replace this before the game begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayerType {
    /// Computer-controlled until lobby/game setup assigns a human controller.
    #[default]
    Computer,
    /// Locally controlled by the current user.
    Human,
}

/// Identity fields copied from a PlayerTemplate during Player::init.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerIdentity {
    /// Stable runtime slot index.
    pub index: PlayerIndex,
    /// Name of the selected PlayerTemplate, or None for the neutral player.
    pub template_name: Option<String>,
    /// Player side copied from PlayerTemplate::getSide.
    pub side: String,
    /// Base faction side copied from PlayerTemplate::getBaseSide.
    pub base_side: String,
    /// Whether this is an observer template.
    pub observer: bool,
    /// Whether this player starts dead; observers are dead at initialization.
    pub dead: bool,
    /// New Player instances start as computer-controlled upstream.
    pub player_type: PlayerType,
}

impl PlayerIdentity {
    /// Initializes a runtime player slot from a selected PlayerTemplate.
    ///
    /// Passing no template creates the neutral player with empty side identifiers. A template
    /// copies Side and BaseSide, copies its observer flag, and marks observers dead at start,
    /// matching Player::init.
    #[must_use]
    pub fn from_template(
        index: PlayerIndex,
        template: Option<&PlayerTemplateRecord>,
    ) -> Self {
        match template {
            Some(template) => {
                let observer = template.definition.observer;
                Self {
                    index,
                    template_name: Some(template.name.clone()),
                    side: template.definition.side.clone(),
                    base_side: template.definition.base_side.clone(),
                    observer,
                    dead: observer,
                    player_type: PlayerType::Computer,
                }
            }
            None => Self {
                index,
                template_name: None,
                side: String::new(),
                base_side: String::new(),
                observer: false,
                dead: false,
                player_type: PlayerType::Computer,
            },
        }
    }

    /// Whether this identity represents the neutral player rather than a selected template.
    #[must_use]
    pub fn is_neutral(&self) -> bool {
        self.template_name.is_none()
    }
}

/// Fixed-capacity, slot-indexed collection of runtime player identities.
///
/// Slots are stored in index order and are never reordered, matching the upstream PlayerList
/// index semantics used by masks, map sides, and deterministic simulation state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRoster {
    slots: Vec<Option<PlayerIdentity>>,
}

/// Failure while assigning a player slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlayerRosterError {
    /// The requested slot is outside the upstream fixed player range.
    #[error("player index {index} is outside the valid range 0..{max}")]
    IndexOutOfRange {
        /// Requested zero-based slot.
        index: usize,
        /// Exclusive maximum slot count.
        max: usize,
    },
}

impl Default for PlayerRoster {
    fn default() -> Self {
        Self {
            slots: vec![None; MAX_PLAYER_COUNT],
        }
    }
}

impl PlayerRoster {
    /// Creates an empty fixed-capacity roster.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of available player slots.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        MAX_PLAYER_COUNT
    }

    /// Initializes a slot from a template, or as neutral when no template is supplied.
    ///
    /// Reinitializing an occupied slot replaces only that slot and never shifts other players.
    ///
    /// # Errors
    ///
    /// Returns PlayerRosterError::IndexOutOfRange when the index is not below MAX_PLAYER_COUNT.
    pub fn initialize(
        &mut self,
        index: usize,
        template: Option<&PlayerTemplateRecord>,
    ) -> Result<&PlayerIdentity, PlayerRosterError> {
        let player_index =
            PlayerIndex::new(index).ok_or(PlayerRosterError::IndexOutOfRange {
                index,
                max: MAX_PLAYER_COUNT,
            })?;
        self.slots[index] = Some(PlayerIdentity::from_template(player_index, template));
        Ok(self.slots[index].as_ref().expect("slot was initialized"))
    }

    /// Removes one player's runtime identity without moving any other slot.
    ///
    /// # Errors
    ///
    /// Returns PlayerRosterError::IndexOutOfRange when the index is not below MAX_PLAYER_COUNT.
    pub fn remove(&mut self, index: usize) -> Result<Option<PlayerIdentity>, PlayerRosterError> {
        let Some(slot) = self.slots.get_mut(index) else {
            return Err(PlayerRosterError::IndexOutOfRange {
                index,
                max: MAX_PLAYER_COUNT,
            });
        };
        Ok(slot.take())
    }

    /// Returns the identity stored at an index, or None for an empty/out-of-range slot.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&PlayerIdentity> {
        self.slots.get(index).and_then(Option::as_ref)
    }

    /// Iterates occupied slots in ascending player-index order.
    pub fn iter(&self) -> impl Iterator<Item = &PlayerIdentity> {
        self.slots.iter().filter_map(Option::as_ref)
    }

    /// Returns the number of initialized player slots.
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    /// Clears all runtime player identities while preserving the fixed slot capacity.
    pub fn clear(&mut self) {
        self.slots.fill(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ini::tables::player_template::PlayerTemplateStore;

    fn template(source: &str, name: &str) -> PlayerTemplateRecord {
        let document = sage_ini::parse_ini(source, "PlayerTemplate.ini").unwrap();
        PlayerTemplateStore::from_document(&document)
            .unwrap()
            .find_by_name(name)
            .unwrap()
            .clone()
    }

    #[test]
    fn neutral_player_has_empty_side_and_default_computer_state() {
        let identity = PlayerIdentity::from_template(PlayerIndex::new(0).unwrap(), None);
        assert!(identity.is_neutral());
        assert_eq!(identity.side, "");
        assert_eq!(identity.base_side, "");
        assert!(!identity.observer);
        assert!(!identity.dead);
        assert_eq!(identity.player_type, PlayerType::Computer);
    }

    #[test]
    fn player_init_copies_side_and_base_side_and_marks_observers_dead() {
        let america = template(
            "PlayerTemplate FactionAmerica\nSide = America\nBaseSide = America\nPlayableSide = Yes\nEnd\n",
            "FactionAmerica",
        );
        let observer = template(
            "PlayerTemplate FactionObserver\nSide = Observer\nBaseSide = Observer\nIsObserver = Yes\nEnd\n",
            "FactionObserver",
        );
        let player = PlayerIdentity::from_template(PlayerIndex::new(2).unwrap(), Some(&america));
        assert_eq!(player.index.get(), 2);
        assert_eq!(player.template_name.as_deref(), Some("FactionAmerica"));
        assert_eq!(player.side, "America");
        assert_eq!(player.base_side, "America");
        assert!(!player.observer);
        assert!(!player.dead);

        let spectator =
            PlayerIdentity::from_template(PlayerIndex::new(3).unwrap(), Some(&observer));
        assert!(spectator.observer);
        assert!(spectator.dead);
    }

    #[test]
    fn roster_preserves_slot_indices_and_reinitializes_in_place() {
        let america = template(
            "PlayerTemplate FactionAmerica\nSide = America\nBaseSide = America\nPlayableSide = Yes\nEnd\n",
            "FactionAmerica",
        );
        let china = template(
            "PlayerTemplate FactionChina\nSide = China\nBaseSide = China\nPlayableSide = Yes\nEnd\n",
            "FactionChina",
        );
        let mut roster = PlayerRoster::new();
        roster.initialize(4, Some(&america)).unwrap();
        roster.initialize(1, Some(&china)).unwrap();

        assert_eq!(roster.capacity(), 16);
        assert_eq!(roster.player_count(), 2);
        assert_eq!(roster.get(1).unwrap().side, "China");
        assert_eq!(roster.get(4).unwrap().side, "America");
        assert_eq!(
            roster.iter().map(|player| player.index.get()).collect::<Vec<_>>(),
            [1, 4]
        );

        roster.initialize(4, None).unwrap();
        assert!(roster.get(4).unwrap().is_neutral());
        assert_eq!(roster.player_count(), 2);
    }

    #[test]
    fn roster_rejects_indices_outside_the_fixed_player_limit() {
        let mut roster = PlayerRoster::new();
        assert_eq!(
            roster.initialize(MAX_PLAYER_COUNT, None),
            Err(PlayerRosterError::IndexOutOfRange {
                index: MAX_PLAYER_COUNT,
                max: MAX_PLAYER_COUNT,
            })
        );
        assert!(roster.get(MAX_PLAYER_COUNT).is_none());
        assert!(matches!(
            roster.remove(MAX_PLAYER_COUNT),
            Err(PlayerRosterError::IndexOutOfRange { .. })
        ));
    }
}
