//! Item, technique, attack, enemy and party-growth tables: `items`,
//! `battle_attacks`, `battle_enemies` and `battle_party`.

use super::super::cursor::DataRecord;
use super::super::format::{Data, DataError};
use super::{CHARACTERS, MEMBERS, read_bool, record};

// ---- items_tables.h ----

pub const ITEMS: usize = 242;
pub const FIRST_ARMOUR: usize = 0x5A;
pub const FIRST_HELMET: usize = 0x7B;
pub const FIRST_ACCESSORY: usize = 0x94;
pub const FIRST_USED_ITEM: usize = 0xBC;
pub const WEAPONS: usize = FIRST_ARMOUR;
pub const ARMOURS: usize = FIRST_ACCESSORY - FIRST_ARMOUR;
pub const ACCESSORIES: usize = FIRST_USED_ITEM - FIRST_ACCESSORY;
pub const USED_ITEMS: usize = ITEMS - FIRST_USED_ITEM;
pub const FIGURE_RAISES: usize = 22;
pub const TECHNIQUES: usize = 117;
pub const PLAIN_TECHNIQUES: usize = TECHNIQUES;
pub const TECHNIQUE_RECORDS: usize = TECHNIQUES + CHARACTERS;
pub const FIRST_PAIR_TECHNIQUE: usize = 0x39;
pub const FIRST_TRIPLE_TECHNIQUE: usize = 0x66;
pub const OWN_TECHNIQUES: usize = 8;
pub const STEPS: usize = 3;
pub const STEP_NONE: u8 = 0xFF;
pub const CHARACTER_NONE: u8 = 0xFF;
pub const TECHNIQUE_PAIRS: usize = 15;
pub const TECHNIQUE_GROUPS: usize = 30;
pub const GROUPS_THAT_LEARN: usize = 25;
pub const ITEM_FOR_BATTLE: u8 = 0x80;
pub const ITEM_OF_THE_STORY: u8 = 0x10;
pub const ITEM_KEY: u8 = 0x08;
pub const ITEM_NOT_FOR_SALE: u8 = 0x04;
pub const ITEM_FOR_MENU: u8 = 0x02;
pub const ELEMENT_BITS: u8 = 0xF0;
pub const RAISE_POWER: u8 = 0x80;
pub const RAISE_SPEED: u8 = 0x40;
pub const RAISE_STAMINA: u8 = 0x20;
pub const RAISE_ACCURACY: u8 = 0x10;
pub const RAISE_EVASION: u8 = 0x08;
pub const RAISE_MAGIC: u8 = 0x04;
pub const RAISE_MAGIC_DEFENCE: u8 = 0x02;
pub const WEAPON_BARE_HANDS: u8 = 0x44;
pub const ACCESSORY_QUARTER_MORE_LIFE: u8 = 0xA0;
pub const ACCESSORY_HALF_MORE_LIFE: u8 = 0xA1;
pub const ACCESSORY_HALF_COST: u8 = 0xA2;
pub const ACCESSORY_QUARTER_COST: u8 = 0xA3;
pub const ACCESSORY_THIEF: u8 = 0xA5;
pub const ACCESSORY_MONEY: u8 = 0xA9;
pub const ACCESSORY_CLEAR_MIND: u8 = 0xAB;
pub const ACCESSORY_SURER_CRITICAL: u8 = 0xB3;
pub const USE_HEALS: u8 = 0x80;
pub const USE_GIVES_STATE: u8 = 0x40;
pub const USE_BY_CHANCE: u8 = 0x10;
pub const USE_SHELTER: u8 = 0x08;
pub const USE_CURES: u8 = 0x04;
pub const USE_RAISES: u8 = 0x02;
pub const HEALS_HP: u8 = 0x80;
pub const HEALS_MP: u8 = 0x40;
pub const HEALS_LOOKS: u8 = 0x03;
pub const STATE_ROW_NONE: u8 = 0xFF;
pub const HEALS_ALL: u8 = 0x0F;
pub const REACH_ONE_FRIEND: u8 = 0x00;
pub const REACH_OWN_SIDE: u8 = 0x01;
pub const REACH_SELF: u8 = 0x02;
pub const REACH_FALLEN_FRIEND: u8 = 0x03;
pub const REACH_WHOLE_PARTY: u8 = 0x04;
pub const REACH_ONE_ENEMY: u8 = 0x07;
pub const REACH_OTHER_SIDE: u8 = 0x08;
pub const REACH_KIND: u8 = 0x7F;
pub const REACH_HEALS: u8 = 0x80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TargetReach {
    #[default]
    OneFriend = 0x00,
    OwnSide = 0x01,
    SelfTarget = 0x02,
    FallenFriend = 0x03,
    WholeParty = 0x04,
    OneEnemy = 0x07,
    OtherSide = 0x08,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum FighterField {
    #[default]
    States = 0,
    Guards = 5,
    GearStates = 8,
    Weapon = 10,
    Power = 11,
    Stamina = 12,
    Speed = 13,
    Magic = 14,
    Accuracy = 15,
    Evasion = 16,
    MagicDefence = 17,
    Attack = 18,
    Defence = 19,
    Elements = 20,
    Level = 24,
    Fields = 25,
    None = 0xFF,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemFacts {
    pub value: u16,
    pub flags: u8,
    pub wearers: u8,
    pub extras: u8,
    pub strength: u8,
    pub element_bonus: u8,
    pub elements: u8,
}

record!(ItemFacts, 8, r => {
    let value = r.u16()?;
    let flags = r.u8()?;
    let wearers = r.u8()?;
    let extras = r.u8()?;
    let strength = r.u8()?;
    let element_bonus = r.u8()?;
    let elements = r.u8()?;
    ItemFacts { value, flags, wearers, extras, strength, element_bonus, elements }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureRaise {
    pub figures: u8,
    pub amount: u8,
}

record!(FigureRaise, 2, r => {
    let figures = r.u8()?;
    let amount = r.u8()?;
    FigureRaise { figures, amount }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponRecord {
    pub power: u8,
    pub critical_chance: u8,
    pub effect: u8,
}

record!(WeaponRecord, 3, r => {
    let power = r.u8()?;
    let critical_chance = r.u8()?;
    let effect = r.u8()?;
    WeaponRecord { power, critical_chance, effect }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmourRecord {
    pub defence: u8,
    pub field: u8,
    pub bits: u8,
}

record!(ArmourRecord, 3, r => {
    let defence = r.u8()?;
    let field = r.u8()?;
    let bits = r.u8()?;
    ArmourRecord { defence, field, bits }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessoryRecord {
    pub field: u8,
    pub bits: u8,
    pub extras: u8,
    pub answer_chance: u8,
}

record!(AccessoryRecord, 4, r => {
    let field = r.u8()?;
    let bits = r.u8()?;
    let extras = r.u8()?;
    let answer_chance = r.u8()?;
    AccessoryRecord { field, bits, extras, answer_chance }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemUse {
    pub kind: u8,
    pub heals: u8,
    pub amount: u8,
    pub strength: u8,
    pub lifts_fallen: bool,
    pub cures_and_heals: bool,
    pub state_row: u8,
    pub state_bits: u8,
    pub reach: u8,
}

record!(ItemUse, 9, r => {
    let kind = r.u8()?;
    let heals = r.u8()?;
    let amount = r.u8()?;
    let strength = r.u8()?;
    let lifts_fallen = read_bool(r)?;
    let cures_and_heals = read_bool(r)?;
    let state_row = r.u8()?;
    let state_bits = r.u8()?;
    let reach = r.u8()?;
    ItemUse {
        kind,
        heals,
        amount,
        strength,
        lifts_fallen,
        cures_and_heals,
        state_row,
        state_bits,
        reach,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechniqueRecord {
    pub characters: [u8; STEPS],
    pub costs: [u8; STEPS],
    pub waits: [u8; STEPS],
    pub steps: [u8; STEPS],
    pub effects: [u8; STEPS],
    pub reach: u8,
    pub area: u8,
    pub needs_leave: bool,
    pub steps_added: u8,
    pub cannot_miss: bool,
    pub strikes_every_kind: bool,
    pub miss_ends: bool,
    pub plain: bool,
    pub elements: u8,
}

record!(TechniqueRecord, 24, r => {
    let characters = <[u8; STEPS] as DataRecord>::read(r)?;
    let costs = <[u8; STEPS] as DataRecord>::read(r)?;
    let waits = <[u8; STEPS] as DataRecord>::read(r)?;
    let steps = <[u8; STEPS] as DataRecord>::read(r)?;
    let effects = <[u8; STEPS] as DataRecord>::read(r)?;
    let reach = r.u8()?;
    let area = r.u8()?;
    let needs_leave = read_bool(r)?;
    let steps_added = r.u8()?;
    let cannot_miss = read_bool(r)?;
    let strikes_every_kind = read_bool(r)?;
    let miss_ends = read_bool(r)?;
    let plain = read_bool(r)?;
    let elements = r.u8()?;
    TechniqueRecord {
        characters,
        costs,
        waits,
        steps,
        effects,
        reach,
        area,
        needs_leave,
        steps_added,
        cannot_miss,
        strikes_every_kind,
        miss_ends,
        plain,
        elements,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechniqueGroup {
    pub characters: [u8; 3],
    pub first: u8,
    pub count: u8,
    pub needs: [[u8; 3]; 3],
}

record!(TechniqueGroup, 14, r => {
    let characters = <[u8; 3] as DataRecord>::read(r)?;
    let first = r.u8()?;
    let count = r.u8()?;
    let needs = <[[u8; 3]; 3] as DataRecord>::read(r)?;
    TechniqueGroup { characters, first, count, needs }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    pub power: u8,
    pub stamina: u8,
    pub speed: u8,
    pub magic: u8,
    pub accuracy: u8,
    pub evasion: u8,
    pub magic_defence: u8,
}

record!(Abilities, 7, r => {
    let power = r.u8()?;
    let stamina = r.u8()?;
    let speed = r.u8()?;
    let magic = r.u8()?;
    let accuracy = r.u8()?;
    let evasion = r.u8()?;
    let magic_defence = r.u8()?;
    Abilities { power, stamina, speed, magic, accuracy, evasion, magic_defence }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Character {
    pub number: u8,
    pub marks: u8,
    pub hp: u16,
    pub hp_most: u16,
    pub mp: u16,
    pub mp_most: u16,
    pub abilities: Abilities,
    pub level: u8,
    pub experience: u32,
    pub technique_points: u32,
    pub kind_bits: u8,
    pub enemy_kind: u8,
    pub own_attack: u8,
    pub states: [u8; 5],
    pub guards: [u8; 3],
    pub gear_states: [u8; 2],
    pub helmet: u8,
    pub armour: u8,
    pub weapon: u8,
    pub accessory: u8,
    pub experience_wanted: u16,
    pub points_wanted: u16,
    pub raised: Abilities,
    pub with_gear: Abilities,
    pub attack: u8,
    pub defence: u8,
    pub hp_most_with_gear: u16,
}

record!(Character, 68, r => {
    let number = r.u8()?;
    let marks = r.u8()?;
    let hp = r.u16()?;
    let hp_most = r.u16()?;
    let mp = r.u16()?;
    let mp_most = r.u16()?;
    let abilities = Abilities::read(r)?;
    let level = r.u8()?;
    r.skip(2)?;
    let experience = r.u32()?;
    let technique_points = r.u32()?;
    let kind_bits = r.u8()?;
    let enemy_kind = r.u8()?;
    let own_attack = r.u8()?;
    let states = <[u8; 5] as DataRecord>::read(r)?;
    let guards = <[u8; 3] as DataRecord>::read(r)?;
    let gear_states = <[u8; 2] as DataRecord>::read(r)?;
    let helmet = r.u8()?;
    let armour = r.u8()?;
    let weapon = r.u8()?;
    let accessory = r.u8()?;
    r.skip(1)?;
    let experience_wanted = r.u16()?;
    let points_wanted = r.u16()?;
    let raised = Abilities::read(r)?;
    let with_gear = Abilities::read(r)?;
    let attack = r.u8()?;
    let defence = r.u8()?;
    let hp_most_with_gear = r.u16()?;
    Character {
        number,
        marks,
        hp,
        hp_most,
        mp,
        mp_most,
        abilities,
        level,
        experience,
        technique_points,
        kind_bits,
        enemy_kind,
        own_attack,
        states,
        guards,
        gear_states,
        helmet,
        armour,
        weapon,
        accessory,
        experience_wanted,
        points_wanted,
        raised,
        with_gear,
        attack,
        defence,
        hp_most_with_gear,
    }
});

#[derive(Clone, Debug)]
pub struct ItemsTables {
    pub item_facts: Vec<ItemFacts>,
    pub figure_raises: Vec<FigureRaise>,
    pub weapon_records: Vec<WeaponRecord>,
    pub armour_records: Vec<ArmourRecord>,
    pub accessory_records: Vec<AccessoryRecord>,
    pub item_uses: Vec<ItemUse>,
    pub technique_records: Vec<TechniqueRecord>,
    pub technique_groups: Vec<TechniqueGroup>,
    pub start_characters: Vec<Character>,
    pub character_elements: Vec<u8>,
}

impl ItemsTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            item_facts: data.records::<ItemFacts>("item_facts", ITEMS as u32)?,
            figure_raises: data
                .records::<FigureRaise>("figure_raises", FIGURE_RAISES as u32)?,
            weapon_records: data.records::<WeaponRecord>("weapon_records", WEAPONS as u32)?,
            armour_records: data.records::<ArmourRecord>("armour_records", ARMOURS as u32)?,
            accessory_records: data
                .records::<AccessoryRecord>("accessory_records", ACCESSORIES as u32)?,
            item_uses: data.records::<ItemUse>("item_uses", USED_ITEMS as u32)?,
            technique_records: data
                .records::<TechniqueRecord>("technique_records", TECHNIQUE_RECORDS as u32)?,
            technique_groups: data
                .records::<TechniqueGroup>("technique_groups", TECHNIQUE_GROUPS as u32)?,
            start_characters: data
                .records::<Character>("start_characters", CHARACTERS as u32)?,
            character_elements: data
                .records::<u8>("character_elements", CHARACTERS as u32)?,
        })
    }
}

// ---- battle_attacks_tables.h ----

pub const ALL_POINTS: u8 = 0x0F;
pub const ATTACK_STEPS: usize = 69;
pub const ENEMY_TECHNIQUES: usize = 255;
pub const ENEMY_BLOWS: usize = 22;
pub const ADDED_EFFECTS: usize = 57;
pub const STRIKE_AREAS: usize = 12;
pub const SORT_UNANSWERED: u8 = 0x08;
pub const SORT_BLOW: u8 = 0x04;
pub const SORT_MAGIC: u8 = 0x02;
pub const SORT_FROM_AFAR: u8 = 0x01;
pub const STEP_KINDS: u8 = 9;
pub const STRENGTH_KINDS: u8 = 7;
pub const EFFECT_KINDS: u8 = 21;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum StepKind {
    #[default]
    Heal = 0,
    Cure = 1,
    GiveState = 2,
    Strike = 3,
    Drain = 5,
    Steal = 6,
    HealForLife = 7,
    StrikeAgain = 8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum StrengthKind {
    #[default]
    None = 0,
    FromPower = 1,
    FromAccuracy = 2,
    FromMagic = 3,
    FromAttack = 4,
    FromFists = 5,
    FromLostLife = 6,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum EffectKind {
    #[default]
    None = 0,
    Critical = 1,
    Scale = 2,
    AgainstKind = 3,
    ForTheFallen = 4,
    ByClock = 5,
    RandomState = 6,
    StateForKind = 7,
    State = 8,
    AllButOne = 9,
    Element = 10,
    ScaleAndElement = 11,
    BetterLoot = 12,
    HalveLife = 13,
    ClearBits = 14,
    LastFigure = 15,
    FellsAttacker = 16,
    FellsTarget = 17,
    Fell = 18,
    CriticalDoubled = 19,
    CriticalMost = 20,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum AreaMiddle {
    #[default]
    First = 0,
    Target = 1,
    Second = 2,
    Actor = 3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackStep {
    pub kind: u8,
    pub heals: u8,
    pub strength: u8,
    pub lifts_fallen: bool,
    pub cures_and_heals: bool,
    pub state_row: u8,
    pub state_bits: u8,
    pub chance: u8,
    pub magic_divisor: u8,
    pub times: u8,
    pub strength_kind: u8,
    pub power: u8,
    pub accuracy_field: u8,
    pub evasion_field: u8,
    pub defence_field: u8,
    pub defence_quarters: u8,
    pub always_hits: bool,
    pub strikes_every_kind: bool,
    pub spared_kinds: u8,
    pub past_shield: bool,
    pub past_barrier: bool,
    pub weapon_effect_too: bool,
    pub second_look_miss: bool,
    pub second_look_spared: bool,
}

record!(AttackStep, 24, r => {
    let kind = r.u8()?;
    let heals = r.u8()?;
    let strength = r.u8()?;
    let lifts_fallen = read_bool(r)?;
    let cures_and_heals = read_bool(r)?;
    let state_row = r.u8()?;
    let state_bits = r.u8()?;
    let chance = r.u8()?;
    let magic_divisor = r.u8()?;
    let times = r.u8()?;
    let strength_kind = r.u8()?;
    let power = r.u8()?;
    let accuracy_field = r.u8()?;
    let evasion_field = r.u8()?;
    let defence_field = r.u8()?;
    let defence_quarters = r.u8()?;
    let always_hits = read_bool(r)?;
    let strikes_every_kind = read_bool(r)?;
    let spared_kinds = r.u8()?;
    let past_shield = read_bool(r)?;
    let past_barrier = read_bool(r)?;
    let weapon_effect_too = read_bool(r)?;
    let second_look_miss = read_bool(r)?;
    let second_look_spared = read_bool(r)?;
    AttackStep {
        kind,
        heals,
        strength,
        lifts_fallen,
        cures_and_heals,
        state_row,
        state_bits,
        chance,
        magic_divisor,
        times,
        strength_kind,
        power,
        accuracy_field,
        evasion_field,
        defence_field,
        defence_quarters,
        always_hits,
        strikes_every_kind,
        spared_kinds,
        past_shield,
        past_barrier,
        weapon_effect_too,
        second_look_miss,
        second_look_spared,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyAttack {
    pub step: AttackStep,
    pub effect: u8,
    pub elements: u8,
    pub reach: u8,
    pub area: u8,
    pub special: bool,
}

record!(EnemyAttack, 29, r => {
    let step = AttackStep::read(r)?;
    let effect = r.u8()?;
    let elements = r.u8()?;
    let reach = r.u8()?;
    let area = r.u8()?;
    let special = read_bool(r)?;
    EnemyAttack { step, effect, elements, reach, area, special }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AddedEffect {
    pub kind: u8,
    pub chance: u8,
    pub times: u8,
    pub over: u8,
    pub kinds: u8,
    pub field: u8,
    pub bits: u8,
}

record!(AddedEffect, 7, r => {
    let kind = r.u8()?;
    let chance = r.u8()?;
    let times = r.u8()?;
    let over = r.u8()?;
    let kinds = r.u8()?;
    let field = r.u8()?;
    let bits = r.u8()?;
    AddedEffect { kind, chance, times, over, kinds, field, bits }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StrikeArea {
    pub shape: u8,
    pub middle: u8,
    pub size: u8,
    pub ends_at_target: bool,
}

record!(StrikeArea, 4, r => {
    let shape = r.u8()?;
    let middle = r.u8()?;
    let size = r.u8()?;
    let ends_at_target = read_bool(r)?;
    StrikeArea { shape, middle, size, ends_at_target }
});

#[derive(Clone, Debug)]
pub struct BattleAttacksTables {
    pub attack_steps: Vec<AttackStep>,
    pub enemy_techniques: Vec<EnemyAttack>,
    pub enemy_blows: Vec<EnemyAttack>,
    pub added_effects: Vec<AddedEffect>,
    pub strike_areas: Vec<StrikeArea>,
}

impl BattleAttacksTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            attack_steps: data.records::<AttackStep>("attack_steps", ATTACK_STEPS as u32)?,
            enemy_techniques: data
                .records::<EnemyAttack>("enemy_techniques", ENEMY_TECHNIQUES as u32)?,
            enemy_blows: data.records::<EnemyAttack>("enemy_blows", ENEMY_BLOWS as u32)?,
            added_effects: data
                .records::<AddedEffect>("added_effects", ADDED_EFFECTS as u32)?,
            strike_areas: data.records::<StrikeArea>("strike_areas", STRIKE_AREAS as u32)?,
        })
    }
}

// ---- battle_enemies_tables.h ----

pub const ENEMY_KINDS: usize = 256;
pub const SCRIPT_BERSERK: usize = ENEMY_KINDS;
pub const SCRIPT_CONFUSED: usize = ENEMY_KINDS + 1;
pub const ENEMY_SCRIPTS: usize = ENEMY_KINDS + 2;
pub const SCRIPT_CHANGES: usize = 5;
pub const TARGET_CHOICES: u8 = 24;
pub const SCRIPT_CONDITION_KINDS: u8 = 22;
pub const SCRIPT_ACTION_KINDS: u8 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TargetChoice {
    #[default]
    Nobody = 0,
    WholeParty = 1,
    SelfTarget = 2,
    LastAttacker = 3,
    MemberByChance = 4,
    NearestMember = 5,
    FarthestMember = 6,
    WeakestMember = 7,
    StrongestMember = 8,
    SleepingMember = 9,
    OtherEnemies = 10,
    AllEnemies = 11,
    NearestOtherEnemy = 12,
    FarthestOtherEnemy = 13,
    OtherEnemyByChance = 14,
    WeakestEnemy = 15,
    FirstEnemyPlace = 16,
    FirstEnemyPlace2 = 17,
    FirstEnemyPlace3 = 18,
    FirstEnemyPlace4 = 19,
    FirstEnemyPlace5 = 20,
    FirstEnemyPlace6 = 21,
    FirstEnemyPlace7 = 22,
    FirstEnemyPlace8 = 23,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ScriptConditionKind {
    #[default]
    Always = 0,
    HalfLife = 1,
    InState = 2,
    IsKind = 3,
    EnemyPresent = 4,
    FewEnemies = 5,
    Counter = 6,
    HpAtMost = 7,
    FieldAtLeast = 8,
    FieldAtMost = 9,
    FieldIs = 10,
    Within32 = 11,
    Within48 = 12,
    NotOnTheLeft = 13,
    HitByTechnique = 14,
    HitByNumber = 15,
    HitBySpecial = 16,
    HitByElement = 17,
    Chance = 18,
    OnlyKindLeft = 19,
    FewMembers = 20,
    StruckDown = 21,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ScriptActionKind {
    #[default]
    Walk = 0,
    AttackTarget = 1,
    UseTechnique = 2,
    OneOfFour = 3,
    Replace = 4,
    Die = 5,
    Change = 6,
    CountUp = 7,
    CountFromZero = 8,
    Raise = 9,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ComesWith {
    #[default]
    All = 0,
    Half = 1,
    Left = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ChangeWay {
    #[default]
    Set = 0,
    Add = 1,
    Take = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyRecord {
    pub hp: u16,
    pub level: u8,
    pub guards: [u8; 3],
    pub gear_states: [u8; 2],
    pub stamina: u8,
    pub speed: u8,
    pub magic: u8,
    pub accuracy: u8,
    pub evasion: u8,
    pub magic_defence: u8,
    pub attack: u8,
    pub defence: u8,
    pub elements: [u8; 4],
    pub kind_bits: u8,
    pub enemy_kind: u8,
    pub own_attack: u8,
}

record!(EnemyRecord, 24, r => {
    let hp = r.u16()?;
    let level = r.u8()?;
    let guards = <[u8; 3] as DataRecord>::read(r)?;
    let gear_states = <[u8; 2] as DataRecord>::read(r)?;
    let stamina = r.u8()?;
    let speed = r.u8()?;
    let magic = r.u8()?;
    let accuracy = r.u8()?;
    let evasion = r.u8()?;
    let magic_defence = r.u8()?;
    let attack = r.u8()?;
    let defence = r.u8()?;
    let elements = <[u8; 4] as DataRecord>::read(r)?;
    let kind_bits = r.u8()?;
    let enemy_kind = r.u8()?;
    let own_attack = r.u8()?;
    r.skip(1)?;
    EnemyRecord {
        hp,
        level,
        guards,
        gear_states,
        stamina,
        speed,
        magic,
        accuracy,
        evasion,
        magic_defence,
        attack,
        defence,
        elements,
        kind_bits,
        enemy_kind,
        own_attack,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyLoot {
    pub experience: u16,
    pub money: u16,
    pub dropped_item: u8,
    pub robbed_item: u8,
    pub technique_points: u8,
}

record!(EnemyLoot, 8, r => {
    let experience = r.u16()?;
    let money = r.u16()?;
    let dropped_item = r.u8()?;
    let robbed_item = r.u8()?;
    let technique_points = r.u8()?;
    r.skip(1)?;
    EnemyLoot { experience, money, dropped_item, robbed_item, technique_points }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptCondition {
    pub kind: u8,
    pub who: u8,
    pub field: u8,
    pub otherwise: bool,
    pub special: bool,
    pub number: u16,
}

record!(ScriptCondition, 8, r => {
    let kind = r.u8()?;
    let who = r.u8()?;
    let field = r.u8()?;
    let otherwise = read_bool(r)?;
    let special = read_bool(r)?;
    r.skip(1)?;
    let number = r.u16()?;
    ScriptCondition { kind, who, field, otherwise, special, number }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptChange {
    pub field: u8,
    pub way: u8,
    pub value: u8,
}

record!(ScriptChange, 3, r => {
    let field = r.u8()?;
    let way = r.u8()?;
    let value = r.u8()?;
    ScriptChange { field, way, value }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptAction {
    pub kind: u8,
    pub who: u8,
    pub number: u8,
    pub move_kind: u8,
    pub partners: [u8; 2],
    pub line: u8,
    pub called: u8,
    pub comes_with: u8,
    pub change_count: u8,
    pub changes: [ScriptChange; SCRIPT_CHANGES],
}

record!(ScriptAction, 25, r => {
    let kind = r.u8()?;
    let who = r.u8()?;
    let number = r.u8()?;
    let move_kind = r.u8()?;
    let partners = <[u8; 2] as DataRecord>::read(r)?;
    let line = r.u8()?;
    let called = r.u8()?;
    let comes_with = r.u8()?;
    let change_count = r.u8()?;
    let changes = <[ScriptChange; SCRIPT_CHANGES] as DataRecord>::read(r)?;
    ScriptAction {
        kind,
        who,
        number,
        move_kind,
        partners,
        line,
        called,
        comes_with,
        change_count,
        changes,
    }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptPart {
    pub first_condition: u16,
    pub first_action: u16,
    pub conditions: u8,
    pub actions: u8,
}

record!(ScriptPart, 6, r => {
    let first_condition = r.u16()?;
    let first_action = r.u16()?;
    let conditions = r.u8()?;
    let actions = r.u8()?;
    ScriptPart { first_condition, first_action, conditions, actions }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyScript {
    pub first_part: u16,
    pub turn_parts: u8,
    pub answer_parts: u8,
}

record!(EnemyScript, 4, r => {
    let first_part = r.u16()?;
    let turn_parts = r.u8()?;
    let answer_parts = r.u8()?;
    EnemyScript { first_part, turn_parts, answer_parts }
});

#[derive(Clone, Debug)]
pub struct BattleEnemiesTables {
    pub enemy_records: Vec<EnemyRecord>,
    pub enemy_loot: Vec<EnemyLoot>,
    pub enemy_scripts: Vec<EnemyScript>,
    pub script_parts: Vec<ScriptPart>,
    pub script_conditions: Vec<ScriptCondition>,
    pub script_actions: Vec<ScriptAction>,
}

impl BattleEnemiesTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            enemy_records: data.records::<EnemyRecord>("enemy_records", ENEMY_KINDS as u32)?,
            enemy_loot: data.records::<EnemyLoot>("enemy_loot", ENEMY_KINDS as u32)?,
            enemy_scripts: data.records::<EnemyScript>("enemy_scripts", ENEMY_SCRIPTS as u32)?,
            script_parts: data.records::<ScriptPart>("script_parts", 0)?,
            script_conditions: data.records::<ScriptCondition>("script_conditions", 0)?,
            script_actions: data.records::<ScriptAction>("script_actions", 0)?,
        })
    }
}

// ---- battle_party_tables.h ----

pub const MOST_LEVEL: usize = 99;
pub const GAIN_STEPS: usize = 4;
pub const BATTLE_SPEEDS: usize = 8;
pub const SPEED_THAT_COUNTS: usize = 16;
pub const SHOW_BATTLES: usize = 3;
pub const RANDOM_NUMBERS: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GainStep {
    pub last_level: u8,
    pub gain: u8,
}

record!(GainStep, 2, r => {
    let last_level = r.u8()?;
    let gain = r.u8()?;
    GainStep { last_level, gain }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShowPoints {
    pub hp: u16,
    pub hp_most: u16,
    pub mp: u16,
    pub mp_most: u16,
}

record!(ShowPoints, 8, r => {
    let hp = r.u16()?;
    let hp_most = r.u16()?;
    let mp = r.u16()?;
    let mp_most = r.u16()?;
    ShowPoints { hp, hp_most, mp, mp_most }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemberOrder {
    pub menu: u8,
    pub kind: u8,
    pub target: u8,
    pub partners: [u8; 2],
    pub number: u8,
}

record!(MemberOrder, 6, r => {
    let menu = r.u8()?;
    let kind = r.u8()?;
    let target = r.u8()?;
    let partners = <[u8; 2] as DataRecord>::read(r)?;
    let number = r.u8()?;
    MemberOrder { menu, kind, target, partners, number }
});

#[derive(Clone, Debug, Default)]
pub struct BattlePartyTables {
    pub hit_point_gains: Vec<[GainStep; GAIN_STEPS]>,
    pub magic_point_gains: Vec<[GainStep; GAIN_STEPS]>,
    pub growth_of_characters: Vec<Abilities>,
    pub experience_for_level: Vec<u16>,
    pub points_for_technique: Vec<[u16; OWN_TECHNIQUES]>,
    pub wait_added_by_speed: Vec<[i8; SPEED_THAT_COUNTS]>,
    pub show_points: Vec<[ShowPoints; CHARACTERS]>,
    pub show_orders: Vec<[MemberOrder; MEMBERS]>,
    pub battle_random_numbers: Vec<u8>,
}

impl BattlePartyTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            hit_point_gains: data
                .records::<[GainStep; GAIN_STEPS]>("hit_point_gains", CHARACTERS as u32)?,
            magic_point_gains: data
                .records::<[GainStep; GAIN_STEPS]>("magic_point_gains", CHARACTERS as u32)?,
            growth_of_characters: data
                .records::<Abilities>("growth_of_characters", CHARACTERS as u32)?,
            experience_for_level: data
                .records::<u16>("experience_for_level", (MOST_LEVEL + 1) as u32)?,
            points_for_technique: data.records::<[u16; OWN_TECHNIQUES]>(
                "points_for_technique",
                CHARACTERS as u32,
            )?,
            wait_added_by_speed: data.records::<[i8; SPEED_THAT_COUNTS]>(
                "wait_added_by_speed",
                BATTLE_SPEEDS as u32,
            )?,
            show_points: data
                .records::<[ShowPoints; CHARACTERS]>("show_points", SHOW_BATTLES as u32)?,
            show_orders: data
                .records::<[MemberOrder; MEMBERS]>("show_orders", SHOW_BATTLES as u32)?,
            battle_random_numbers: data
                .records::<u8>("battle_random_numbers", RANDOM_NUMBERS as u32)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_and_battle_record_sizes_match_convert_formats() {
        assert_eq!(ItemFacts::SIZE, 8);
        assert_eq!(FigureRaise::SIZE, 2);
        assert_eq!(WeaponRecord::SIZE, 3);
        assert_eq!(ArmourRecord::SIZE, 3);
        assert_eq!(AccessoryRecord::SIZE, 4);
        assert_eq!(ItemUse::SIZE, 9);
        assert_eq!(TechniqueRecord::SIZE, 24);
        assert_eq!(TechniqueGroup::SIZE, 14);
        assert_eq!(Abilities::SIZE, 7);
        assert_eq!(Character::SIZE, 68);
        assert_eq!(AttackStep::SIZE, 24);
        assert_eq!(EnemyAttack::SIZE, 29);
        assert_eq!(AddedEffect::SIZE, 7);
        assert_eq!(StrikeArea::SIZE, 4);
        assert_eq!(EnemyRecord::SIZE, 24);
        assert_eq!(EnemyLoot::SIZE, 8);
        assert_eq!(ScriptCondition::SIZE, 8);
        assert_eq!(ScriptChange::SIZE, 3);
        assert_eq!(ScriptAction::SIZE, 25);
        assert_eq!(ScriptPart::SIZE, 6);
        assert_eq!(EnemyScript::SIZE, 4);
        assert_eq!(GainStep::SIZE, 2);
        assert_eq!(ShowPoints::SIZE, 8);
        assert_eq!(MemberOrder::SIZE, 6);
    }
}
