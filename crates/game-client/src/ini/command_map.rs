//! The `CommandMap` block callback (the meta-map keyboard bindings).
//!
//! Ported from: `Core/GameEngine/Source/GameClient/MessageStream/MetaEvent.cpp`
//! (`MetaMap::parseMetaMap`, `TheMetaMapFieldParseTable`) and the block token registered in
//! `INI.cpp` (`CommandMap` → `INI::parseMetaMapDefinition`).
//!
//! The block name is the game-message type the binding applies to; upstream resolves it through
//! `MetaMap::findGameMessageMetaType` and throws `INI_INVALID_DATA` on an unknown name. This port
//! keeps the name as data — the message enum arrives with the `GameMessage` port — and applies the
//! same rule the other tables use: an unknown *field* is a typed error.

sage_ini::ini_block! {
    /// One `CommandMap <message>` binding.
    pub struct CommandMapEntry : "CommandMap" {
        /// Key names (`KeyNames`).
        "Key" => keys: Vec<String>, names = Vec::new();
        /// Transition the binding fires on (`TransitionNames`).
        "Transition" => transition: String, text = String::new();
        /// Modifier keys (`ModifierNames`).
        "Modifiers" => modifiers: Vec<String>, names = Vec::new();
        /// Where the binding is usable (`TheCommandUsableInNames` bit names).
        "UseableIn" => usable_in: Vec<String>, names = Vec::new();
        /// Options-menu category (`CategoryListName`).
        "Category" => category: String, text = String::new();
        /// Localized description.
        "Description" => description: String, text = String::new();
        /// Localized display name.
        "DisplayName" => display_name: String, text = String::new();
    }
}
