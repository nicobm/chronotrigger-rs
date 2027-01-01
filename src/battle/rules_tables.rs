//! The battle tables and draw inputs that the rules modules hand down.

use crate::data::tables::items::{
    AccessoryRecord, AddedEffect, ArmourRecord, AttackStep, EnemyAttack, EnemyLoot, EnemyRecord,
    EnemyScript, FigureRaise, ItemFacts, ItemUse, ScriptAction, ScriptCondition, ScriptPart,
    StrikeArea, TechniqueGroup, TechniqueRecord, WeaponRecord,
};

/// The read-only data tables used while an action is worked out.
#[derive(Clone, Copy, Default)]
pub struct BattleTables<'a> {
    pub attack_steps: &'a [AttackStep],
    pub added_effects: &'a [AddedEffect],
    pub enemy_loot: &'a [EnemyLoot],
    pub item_facts: &'a [ItemFacts],
    pub item_uses: &'a [ItemUse],
    pub techniques: &'a [TechniqueRecord],
    pub enemy_techniques: &'a [EnemyAttack],
    pub enemy_blows: &'a [EnemyAttack],
    pub enemy_records: &'a [EnemyRecord],
    pub enemy_scripts: &'a [EnemyScript],
    pub script_parts: &'a [ScriptPart],
    pub script_conditions: &'a [ScriptCondition],
    pub script_actions: &'a [ScriptAction],
    pub technique_groups: &'a [TechniqueGroup],
    pub figure_raises: &'a [FigureRaise],
    pub armour_records: &'a [ArmourRecord],
    pub accessory_records: &'a [AccessoryRecord],
    pub weapon_records: &'a [WeaponRecord],
    pub character_elements: &'a [u8],
    pub strike_areas: &'a [StrikeArea],
    pub start_characters: &'a [crate::data::tables::items::Character],
}

/// The per-action draw inputs: `SETUP_SHOW` and the 256-number table.
#[derive(Clone, Copy, Default)]
pub struct BattleDraw<'a> {
    pub setup: u8,
    pub numbers: &'a [u8],
}
