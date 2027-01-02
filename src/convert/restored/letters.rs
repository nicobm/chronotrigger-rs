//! `convert/restored/letters.py`: the letters of the three versions as
//! characters, by the numbers they have in the cartridges' fonts.

use std::collections::HashMap;
use std::sync::LazyLock;

pub const AMERICAN: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!?/“”:&()’.,=-+%♪ ♥…∞#";
pub const FIRST_AMERICAN: u16 = 0xA0;
pub const DASH: u16 = 0xF4;
pub const WAVE: u16 = 0xF5;

pub const JAPANESE: &str = "\
バばビびブぶベべボぼガがギぎグぐゲげゴごザざジじズずゼぜゾぞダだ\
ヂぢヅづデでドどヴパぱピぴプぷペぺポぽ0123456789XEG\
ハはヒひフふヘへホほカかキきクくケけコこサさシしスすセせソそタた\
チちツつテてトとウうアあイいエえオおナなニにヌぬネねノのマまミみ\
ヤやユゆヨよワわンんヲをッっャゃムむメめモもラらリりルるレれロろ\
ュゅョょァーィ…ゥ！ェ？ォ／『』。ABYLRHMP、「：～魔王　\
様人大行何私女来臣者出前時事長達士見物妃間気力戦言国世方名理年今\
生城一中話料手勇騎思団子下老入食代聞軍兵強本無俺法所地使待少日先\
山場村心死明祭助作持剣後上家体部空自動連回最神通決伝男逃姿帰知発\
説現立消元父分屋近町命外森度当罪金橋界目安変残不修昔千勝悪殿道賢\
会他定守兄返突続開頭号武走海戻探計器西装感備別撃鳥直親調旅娘白買\
転記天役民乗呼追然終以違有口用同足供早能建北黒古窟防我葉始送高信\
倒成火船未起破飲野誰休礼身好広果院取奥郎復跡多攻弱卵水特母実願太\
東的墟画全廃録失客主正洞性闘仲眠議負必脱要殺病期南島巣切裏新線色\
意底止原売彼愛二功住面向陸具和巨友険危合完常星寿初源刀腕宝込運化\
配品赤平飛工判毒祖在存術次声味風押庫着形急解数歴左良族血怪究相君\
章引紋砂酒漠異貝孫情邪傷付反応暦育電震可種史脳置夢音称限冥遠検弟\
受虹造扉去張落文値番研岩表敵亭宮小深翼等鐘万超光救交楽故似踊封読\
質木令因悲三利都考共吸型歌暴苦影球監製非了岬十過字僕姉視夜永改縦\
操路緑災閉困害雲市結内門精遺鉄予呪活陽恐石印憶襲技虫右望冷態壊報\
処障機宇宙熱牢設裁対輝嵐務希基竜酋泣御玉制測座重許美粉放恵位優角\
進書械刑囚店商盗教経験々単円暗証♪♡・．＋CDF炎氷換姫除宿両倍";
pub const FIRST_JAPANESE: u16 = 0x40;

/// The American font from number `0xA0` on.
pub fn american_letters() -> &'static HashMap<u16, char> {
    static TABLE: LazyLock<HashMap<u16, char>> = LazyLock::new(|| {
        AMERICAN
            .chars()
            .enumerate()
            .map(|(n, letter)| (FIRST_AMERICAN.wrapping_add(n as u16), letter))
            .collect()
    });
    &TABLE
}

/// The American font with Restored's own dash and wave.
pub fn restored_letters() -> &'static HashMap<u16, char> {
    static TABLE: LazyLock<HashMap<u16, char>> = LazyLock::new(|| {
        let mut map = american_letters().clone();
        map.insert(DASH, '—');
        map.insert(WAVE, '~');
        map
    });
    &TABLE
}

/// The reverse of `restored_letters`.
pub fn restored_numbers() -> &'static HashMap<char, u16> {
    static TABLE: LazyLock<HashMap<char, u16>> = LazyLock::new(|| {
        restored_letters()
            .iter()
            .map(|(&number, &letter)| (letter, number))
            .collect()
    });
    &TABLE
}

/// The Japanese font from number `0x40` on.
pub fn japanese_letters() -> &'static HashMap<u16, char> {
    static TABLE: LazyLock<HashMap<u16, char>> = LazyLock::new(|| {
        JAPANESE
            .chars()
            .enumerate()
            .map(|(n, letter)| (FIRST_JAPANESE.wrapping_add(n as u16), letter))
            .collect()
    });
    &TABLE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_cover_the_fonts_they_describe() {
        assert_eq!(AMERICAN.chars().count(), 84);
        assert_eq!(JAPANESE.chars().count(), usize::from(0x300 - FIRST_JAPANESE));
        assert_eq!(american_letters().get(&FIRST_AMERICAN), Some(&'A'));
        assert_eq!(restored_letters().get(&DASH), Some(&'—'));
        assert_eq!(restored_letters().get(&WAVE), Some(&'~'));
        assert_eq!(restored_numbers().get(&'—'), Some(&DASH));
        assert_eq!(japanese_letters().get(&FIRST_JAPANESE), Some(&'バ'));
    }
}
