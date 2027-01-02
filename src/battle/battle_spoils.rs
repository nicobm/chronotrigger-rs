//! `battle_spoils.c`: what a battle brings: collected as the enemies fall, and told at the end.

use crate::system::game::Game;
use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIRST_ENEMY, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::BattleDraw;
use crate::battle::state::{
    BattleState, MESSAGE_EXPERIENCE, MESSAGE_ITEM, MESSAGE_LEVEL, MESSAGE_MONEY,
    MESSAGE_PAIR_TECHNIQUE, MESSAGE_POINTS, MESSAGE_TECHNIQUE, MESSAGE_TRIPLE_TECHNIQUE,
};
use crate::data::tables::items::EnemyLoot;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

pub const SPOILS_BY_CHANCE: usize = 3;
pub const SPOILS_ITEMS: usize = 2 * SPOILS_BY_CHANCE;

const TOPIC_EXPERIENCE: u8 = 0;
const TOPIC_POINTS: u8 = 1;
const TOPIC_MONEY: u8 = 2;
const TOPIC_ITEMS: u8 = 3;
const TOPIC_LEVELS: u8 = 4;
const TOPIC_TECHNIQUES: u8 = 5;
const TOPIC_PAIRS: u8 = 6;
const TOPIC_TRIPLES: u8 = 7;
const TOPICS: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Telling {
    topic: u8,
    member: u8,
    next: u8,
}

fn keep_item(items: &mut [u8], item: u8) {
    let mut i = 0;
    while i < SPOILS_BY_CHANCE && items[i] != item {
        if items[i] == 0 {
            items[i] = item;
            return;
        }
        i += 1;
    }
}

impl BattleState {
    /// `BattleCollectSpoils`: collects what a fallen enemy leaves.
    pub fn battle_collect_spoils(
        &mut self,
        fighter: u8,
        enemy_loot: &[EnemyLoot],
        draw: BattleDraw<'_>,
    ) {
        let kind = self
            .who_takes_part
            .get(usize::from(fighter))
            .copied()
            .unwrap_or(WHO_NONE);
        if kind == WHO_NONE {
            return;
        }
        let loot = enemy_loot.get(usize::from(kind)).copied().unwrap_or_default();
        // Original bug: battle experience and money were 16-bit and began
        // again from 0 above 65535.
        let experience = u32::from((self.spoils.experience as u16).wrapping_add(loot.experience));
        self.spoils.experience = experience;
        let money = u32::from((self.spoils.money as u16).wrapping_add(loot.money));
        self.spoils.money = money;
        let low = (self.spoils.technique_points as u16).wrapping_add(u16::from(loot.technique_points));
        let carry = u32::from((self.spoils.technique_points as u16)
            as u32
            + u16::from(loot.technique_points) as u32
            > 0xFFFF);
        let high = ((self.spoils.technique_points >> 16) & 0xFF).wrapping_add(carry) & 0xFF;
        self.spoils.technique_points = (high << 16) | u32::from(low);
        if loot.dropped_item == 0 {
            return;
        }
        if loot.dropped_item == loot.robbed_item {
            keep_item(&mut self.spoils.items[SPOILS_BY_CHANCE..SPOILS_ITEMS], loot.dropped_item);
        } else {
            let enemy = usize::from(fighter.saturating_sub(FIRST_ENEMY as u8));
            if self.dropped_item_left.get(enemy).copied().unwrap_or(false)
                && self.battle_random_between(100, 0, draw.setup, draw.numbers) < 90
            {
                keep_item(&mut self.spoils.items[..SPOILS_BY_CHANCE], loot.dropped_item);
            }
        }
    }

    /// `BattleExperienceToMoney`.
    pub fn battle_experience_to_money(&mut self) {
        if self.money_for_experience {
            // Original bug: experience and money added as 16-bit words.
            let sum = (self.spoils.experience as u16).wrapping_add(self.spoils.money as u16);
            self.spoils.money = u32::from(sum);
            self.spoils.experience = 0;
        }
    }

    fn tell_amount(&mut self, amount: u32) -> bool {
        self.message_values.numbers[0] = amount;
        amount != 0
    }

    fn make_message(&mut self, telling: &mut Telling) -> bool {
        let member = usize::from(telling.member).min(MEMBERS - 1);
        let news = self.member_news[member];
        let next = telling.next;
        telling.next = telling.next.wrapping_add(1);
        match telling.topic {
            TOPIC_EXPERIENCE => {
                next == 0 && self.spoils.tells_experience && self.tell_amount(self.spoils.experience)
            }
            TOPIC_POINTS => {
                next == 0 && self.spoils.tells_points && self.tell_amount(self.spoils.technique_points)
            }
            TOPIC_MONEY => next == 0 && self.tell_amount(self.spoils.money),
            TOPIC_ITEMS => {
                let mut next = next;
                while usize::from(next) < SPOILS_ITEMS
                    && self.spoils.items[usize::from(next)] == 0
                {
                    next = next.wrapping_add(1);
                }
                telling.next = next.wrapping_add(1);
                if usize::from(next) < SPOILS_ITEMS {
                    self.message_values.item = self.spoils.items[usize::from(next)];
                }
                usize::from(next) < SPOILS_ITEMS
            }
            TOPIC_LEVELS => {
                let who = self.who_stands[member];
                self.message_values.numbers[0] = u32::from(who);
                who != WHO_NONE && next < news.levels
            }
            TOPIC_TECHNIQUES => {
                let who = self.who_stands[member];
                if who == WHO_NONE || next >= news.technique_count {
                    return false;
                }
                self.message_values.numbers[0] = u32::from(who);
                self.message_values.numbers[1] =
                    u32::from(news.techniques.get(usize::from(next)).copied().unwrap_or(0));
                true
            }
            TOPIC_PAIRS => {
                usize::from(next) < usize::from(self.pair_news.count)
                    && self.tell_amount(
                        u32::from(
                            self.pair_news
                                .techniques
                                .get(usize::from(next))
                                .copied()
                                .unwrap_or(0),
                        ),
                    )
            }
            TOPIC_TRIPLES => {
                usize::from(next) < usize::from(self.triple_news.count)
                    && self.tell_amount(
                        u32::from(
                            self.triple_news
                                .techniques
                                .get(usize::from(next))
                                .copied()
                                .unwrap_or(0),
                        ),
                    )
            }
            _ => false,
        }
    }

    fn next_topic(telling: &mut Telling) {
        telling.next = 0;
        if telling.topic == TOPIC_TECHNIQUES && telling.member < (MEMBERS - 1) as u8 {
            telling.member += 1;
            telling.topic = TOPIC_LEVELS;
        } else {
            telling.topic = telling.topic.wrapping_add(1);
        }
    }

    /// `BattleTellSpoils`.
    pub fn battle_tell_spoils(&mut self, chain: &mut FlowChain, host: &mut dyn BattleHost, game: &Game) -> Flow {
        const MESSAGES: [u8; 8] = [
            MESSAGE_EXPERIENCE,
            MESSAGE_POINTS,
            MESSAGE_MONEY,
            MESSAGE_ITEM,
            MESSAGE_LEVEL,
            MESSAGE_TECHNIQUE,
            MESSAGE_PAIR_TECHNIQUE,
            MESSAGE_TRIPLE_TECHNIQUE,
        ];
        const FINDS: u16 = 0;
        const SAYS: u16 = 1;
        let (mut at, mut k) = chain.enter::<Telling>();
        let flow = 'outer: {
            while k.topic < TOPICS {
                if at == FINDS {
                    if !self.make_message(&mut k) {
                        Self::next_topic(&mut k);
                        continue;
                    }
                    at = SAYS;
                }
                let message = MESSAGES.get(usize::from(k.topic)).copied().unwrap_or(MESSAGE_EXPERIENCE);
                if host.battle_gfx_message(self, game, message) == Flow::Waits {
                    break 'outer flow_wait();
                }
                at = FINDS;
            }
            flow_done()
        };
        chain.leave(at, k, flow)
    }
}

const _: () = {
    let _ = (ENEMIES, FIGHTERS, FIRST_ENEMY);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::btlgfx::menus::BattleItem;
    use crate::system::flow::Flow;
    use crate::system::game::Game;

    struct Host {
        shown: Vec<u8>,
        waits_once: bool,
    }

    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            Flow::Done
        }
        fn battle_gfx_clear_fallen(&mut self, _state: &mut BattleState, _request: &crate::system::game::BattleRequest) -> Flow {
            Flow::Done
        }
        fn battle_enter_points(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
        fn battle_gfx_message(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game, number: u8) -> Flow {
            self.shown.push(number);
            if self.waits_once {
                self.waits_once = false;
                Flow::Waits
            } else {
                Flow::Done
            }
        }
    }

    #[test]
    fn spoils_collect_once_and_tell_messages() {
        let mut state = BattleState::default();
        state.who_takes_part[FIRST_ENEMY] = 5;
        state.dropped_item_left[0] = true;
        let mut loot = vec![EnemyLoot::default(); 256];
        loot[5] = EnemyLoot {
            experience: 10,
            money: 20,
            dropped_item: 0x30,
            robbed_item: 0x31,
            technique_points: 3,
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        state.battle_collect_spoils(FIRST_ENEMY as u8, &loot, draw);
        assert_eq!(state.spoils.experience, 10);
        assert_eq!(state.spoils.money, 20);
        assert_eq!(state.spoils.technique_points, 3);
        assert_eq!(state.spoils.items[0], 0x30);
        state.battle_experience_to_money();
        assert_eq!(state.spoils.money, 20);
        state.money_for_experience = true;
        state.battle_experience_to_money();
        assert_eq!(state.spoils.money, 30);
        assert_eq!(state.spoils.experience, 0);

        state.spoils.money = 30;
        state.spoils.tells_experience = true;
        state.spoils.experience = 5;
        state.who_stands[0] = 0;
        state.member_news[0].levels = 1;
        state.pair_news.count = 1;
        state.pair_news.techniques[0] = 4;
        let mut host = Host { shown: vec![], waits_once: true };
        let mut chain = FlowChain::new();
        assert_eq!(state.battle_tell_spoils(&mut chain, &mut host, &Game::default()), Flow::Waits);
        assert_eq!(state.battle_tell_spoils(&mut chain, &mut host, &Game::default()), Flow::Done);
        assert!(host.shown.contains(&MESSAGE_EXPERIENCE));
        assert!(host.shown.contains(&MESSAGE_MONEY));
        assert!(host.shown.contains(&MESSAGE_ITEM));
        assert!(host.shown.contains(&MESSAGE_LEVEL));
        assert!(host.shown.contains(&MESSAGE_PAIR_TECHNIQUE));
        let _ = (BattleItem::default(), Game::default());
    }

    #[test]
    fn spoils_experience_and_money_wrap_at_65535() {
        let mut state = BattleState::default();
        state.who_takes_part[FIRST_ENEMY] = 5;
        let mut loot = vec![EnemyLoot::default(); 256];
        loot[5] = EnemyLoot {
            experience: 0x8000,
            money: 0x9000,
            ..EnemyLoot::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        state.battle_collect_spoils(FIRST_ENEMY as u8, &loot, draw);
        state.battle_collect_spoils(FIRST_ENEMY as u8, &loot, draw);
        assert_eq!(state.spoils.experience, 0);
        assert_eq!(state.spoils.money, 0x2000);
        state.spoils.experience = 0x9000;
        state.spoils.money = 0x8000;
        state.money_for_experience = true;
        state.battle_experience_to_money();
        assert_eq!(state.spoils.money, 0x1000);
        assert_eq!(state.spoils.experience, 0);
    }
}
