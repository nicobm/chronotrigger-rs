//! `pause_panel.c`: the pause screen's items, layout, navigation and drawing.

use crate::input::controls::{Action, NO_CONTROLLER, PAUSE_DOWN, PAUSE_UP};
use crate::movie::MovieQuality;
use crate::pause::art::{
    ArtBox, ArtScreen, ART_HAND, LETTER_DOTS, PauseColour, art_clear, art_hand, art_has_letters,
    art_text, art_text_large, art_window,
};
use crate::pause::saved::{SAVED_ANSWERS_X, SAVED_NO_Y, SAVED_YES_Y};
use crate::pause::{PauseData, PauseHost, PauseItem, PausePage, PauseShows, PauseWord};
use crate::system::types::Language;
use crate::video::picture::{SCREEN_LINES, SCREEN_WIDTH};

const LIST_BOX: ArtBox = ArtBox {
    x: 8,
    y: 8,
    columns: 13,
    rows: 22,
};
const ROWS_BOX: ArtBox = ArtBox {
    x: 112,
    y: 8,
    columns: 17,
    rows: 22,
};
const FOOT_BOX: ArtBox = ArtBox {
    x: 8,
    y: 184,
    columns: 30,
    rows: 4,
};

const LIST_X: i32 = 24;
const FIRST_Y: i32 = 18;
const LIST_DOWN: i32 = 15;
const LIST_WIDE: i32 = 80;
const GROUP_APART: i32 = 14;
const LIST_LINES: i32 = 9;
const ROWS_X: i32 = 120;
const ROW_DOWN: i32 = 12;
const KEY_X: i32 = 184;
const KEY_LETTERS: i32 = 7;
const ROW_WIDE: i32 = 120;
const DEFAULTS_APART: i32 = 4;
const FOOT_X: i32 = 24;
const FOOT_Y: i32 = 196;

const SHORT_DOWN: i32 = 20;
const SHORT_COLUMNS: i32 = 21;
const SHORT_BOX_X: i32 = 44;
const SHORT_X: i32 = 72;
const SHORT_WIDE: i32 = 136;
const SHORT_MIDDLE: i32 = 96;

#[derive(Clone, Copy, Debug)]
struct Place {
    x: i32,
    y: i32,
    wide: i32,
    above: i32,
    high: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    left: f32,
    top: f32,
    dot_wide: f32,
    dot_high: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            dot_wide: 0.0,
            dot_high: 0.0,
        }
    }
}

fn in_words(host: &dyn PauseHost, english: &'static str, japanese: &'static str) -> &'static str {
    if host.language_japanese() {
        japanese
    } else {
        english
    }
}

/// A row's label and what the foot line says of it.
fn item_words(item: PauseItem, japanese: bool) -> (&'static str, &'static str) {
    let words = match item {
        PauseItem::Up => ("Up", "うえ", "Move up", "うえへ"),
        PauseItem::Down => ("Down", "した", "Move down", "したへ"),
        PauseItem::Left => ("Left", "ひだり", "Move left", "ひだりへ"),
        PauseItem::Right => ("Right", "みぎ", "Move right", "みぎへ"),
        PauseItem::Confirm => ("Confirm", "けってい", "Choose, talk, open", "きめる、はなす"),
        PauseItem::Cancel => ("Cancel", "キャンセル", "Go back, hold to dash", "もどる、ダッシュ"),
        PauseItem::Menu => ("Menu", "メニュー", "Open the menu", "メニューをひらく"),
        PauseItem::Exchange => ("Party", "いれかえ", "Who goes along, warp", "なかま、ワープ"),
        PauseItem::Previous => ("Back", "まえ", "Page back, flee", "まえのページ、にげる"),
        PauseItem::Next => ("Next", "つぎ", "Next page, flee", "つぎのページ、にげる"),
        PauseItem::Map => ("Map", "マップ", "Map of the world", "ワールドマップ"),
        PauseItem::Pause => ("Pause", "ポーズ", "This screen", "このがめん"),
        PauseItem::Defaults => ("Defaults", "もとにもどす", "All controls as they were", "そうさをはじめのものにします"),
        PauseItem::Resume => ("Resume", "つづける", "Back to the game", "ゲームにもどります"),
        PauseItem::Save => ("Quick Save", "クイックセーブ", "Save right here", "このばでセーブします"),
        PauseItem::Load => ("Quick Load", "クイックロード", "Go on from the quick save", "クイックセーブからつづけます"),
        PauseItem::Window => ("Screen", "がめん", "Screen", "がめん"),
        PauseItem::Language => ("Language", "ことば", "Language", "ことば"),
        PauseItem::Filter => ("Filter", "フィルター", "Filter", "フィルター"),
        PauseItem::Cinematic => ("Cinematics", "ムービー", "Cinematic Quality", "ムービーのがしつ"),
        PauseItem::Files => ("Add Files", "ついか", "Movies, or Restored", "ムービーなどをくわえます"),
        PauseItem::Title => ("To Title", "タイトルへ", "Unsaved progress is lost", "セーブしていないぶんはきえます"),
        PauseItem::Quit => ("Quit Game", "ゲームをやめる", "Unsaved progress is lost", "セーブしていないぶんはきえます"),
        PauseItem::Yes | PauseItem::No | PauseItem::None => ("", "", "", ""),
    };
    if japanese {
        (words.1, words.3)
    } else {
        (words.0, words.2)
    }
}

fn says_words(word: PauseWord, japanese: bool) -> &'static str {
    let words = match word {
        PauseWord::Nothing => ("", ""),
        PauseWord::NoQuickSave => ("No quick save yet", "クイックセーブがありません"),
        PauseWord::OtherVersion => ("Saved by another version", "べつのバージョンのセーブです"),
        PauseWord::NotWritten => ("Could not be saved", "セーブできませんでした"),
        PauseWord::NotLoaded => ("Could not be loaded", "ロードできませんでした"),
        PauseWord::NextStart => ("Asked at the next start", "つぎにはじめるときにききます"),
    };
    if japanese { words.1 } else { words.0 }
}

fn language_name(language: Language) -> &'static str {
    match language {
        Language::English => "English",
        Language::Japanese => "にほんご",
        Language::Restored => "Restored",
    }
}

fn setting_stands(host: &dyn PauseHost, item: PauseItem) -> String {
    match item {
        PauseItem::Window => in_words(
            host,
            if host.settings().full_screen() {
                "Fullscreen"
            } else {
                "Windowed"
            },
            if host.settings().full_screen() {
                "ぜんがめん"
            } else {
                "ウィンドウ"
            },
        )
        .to_owned(),
        PauseItem::Language => language_name(host.language_wanted()).to_owned(),
        PauseItem::Filter => in_words(
            host,
            if host.settings().cathode_ray() {
                "Cathode Ray"
            } else {
                "Off"
            },
            if host.settings().cathode_ray() {
                "ブラウンかん"
            } else {
                "オフ"
            },
        )
        .to_owned(),
        PauseItem::Cinematic => match host.movie_quality() {
            MovieQuality::High => in_words(host, "High", "こうがしつ").to_owned(),
            MovieQuality::Medium => in_words(host, "Medium", "ふつう").to_owned(),
            MovieQuality::Original | MovieQuality::Cpu => {
                in_words(host, "Original", "オリジナル").to_owned()
            }
        },
        _ => String::new(),
    }
}

// ---- where everything is ----

/// Whether an item is offered on a page.
pub fn offers(page: PausePage, item: PauseItem, host: &dyn PauseHost) -> bool {
    if item == PauseItem::Yes || item == PauseItem::No {
        return page == PausePage::Save || page == PausePage::Load;
    }
    if page != PausePage::First || item == PauseItem::None {
        return false;
    }
    if item.index() <= PauseItem::Defaults.index() {
        return host.controls().can_change();
    }
    if item == PauseItem::Filter {
        return host.settings_has_filter();
    }
    if item == PauseItem::Cinematic {
        return !host.movie_quality().is_cpu();
    }
    if item == PauseItem::Files {
        return host.own_files_can_be_added();
    }
    if item == PauseItem::Window || item == PauseItem::Quit {
        return host.settings_has_window();
    }
    (item != PauseItem::Save && item != PauseItem::Title) || !host.scene_title_shows()
}

fn line_of(item: PauseItem, host: &dyn PauseHost) -> i32 {
    let mut line = 0;
    for before in PauseItem::Resume.index()..item.index() {
        if let Some(before) = PauseItem::from_u8(before as u8)
            && offers(PausePage::First, before, host)
        {
            line += 1;
        }
    }
    line
}

fn short_box(host: &dyn PauseHost) -> ArtBox {
    let lines = line_of(PauseItem::None, host);
    let rows = (lines * SHORT_DOWN + LETTER_DOTS - 1) / LETTER_DOTS + 2;
    ArtBox {
        x: SHORT_BOX_X as i16,
        y: (SHORT_MIDDLE - rows * LETTER_DOTS / 2) as i16,
        columns: SHORT_COLUMNS as u8,
        rows: rows as u8,
    }
}

fn item_place(item: PauseItem, host: &dyn PauseHost) -> Place {
    let groups = i32::from(item.index() >= PauseItem::Window.index())
        + i32::from(item.index() >= PauseItem::Title.index());
    if item == PauseItem::Yes || item == PauseItem::No {
        return Place {
            x: SAVED_ANSWERS_X,
            y: if item == PauseItem::Yes {
                SAVED_YES_Y
            } else {
                SAVED_NO_Y
            },
            wide: 4 * LETTER_DOTS,
            above: LETTER_DOTS / 2,
            high: SAVED_NO_Y - SAVED_YES_Y,
        };
    }
    if !host.controls().can_change() {
        let first = i32::from(short_box(host).y) + 2 * LETTER_DOTS;
        return Place {
            x: SHORT_X,
            y: first + line_of(item, host) * SHORT_DOWN,
            wide: SHORT_WIDE,
            above: LETTER_DOTS,
            high: SHORT_DOWN,
        };
    }
    if item.index() <= PauseItem::Defaults.index() {
        let apart = if item == PauseItem::Defaults {
            DEFAULTS_APART
        } else {
            0
        };
        return Place {
            x: ROWS_X,
            y: FIRST_Y + item.index() as i32 * ROW_DOWN + apart,
            wide: ROW_WIDE,
            above: 2,
            high: ROW_DOWN,
        };
    }
    let closer = i32::from(line_of(PauseItem::None, host) > LIST_LINES);
    Place {
        x: LIST_X,
        y: FIRST_Y
            + line_of(item, host) * (LIST_DOWN - closer)
            + groups * (GROUP_APART - 2 * closer),
        wide: LIST_WIDE,
        above: 2,
        high: LIST_DOWN - closer,
    }
}

// ---- going from one to the next ----

fn range_of(item: PauseItem) -> (i32, i32) {
    if item.index() <= PauseItem::Defaults.index() {
        (0, PauseItem::Defaults.index() as i32 + 1)
    } else if item.index() <= PauseItem::Quit.index() {
        (PauseItem::Resume.index() as i32, PauseItem::Quit.index() as i32 + 1)
    } else {
        (PauseItem::Yes.index() as i32, PauseItem::No.index() as i32 + 1)
    }
}

fn next_in_list(
    page: PausePage,
    from: PauseItem,
    up: bool,
    host: &dyn PauseHost,
) -> PauseItem {
    let (first, end) = range_of(from);
    let count = end - first;
    let mut item = from.index() as i32;
    loop {
        item = first + (item - first + if up { count - 1 } else { 1 }) % count;
        if item == from.index() as i32 {
            break;
        }
        if let Some(candidate) = PauseItem::from_u8(item as u8)
            && offers(page, candidate, host)
        {
            break;
        }
    }
    PauseItem::from_u8(item as u8).unwrap_or(from)
}

fn nearest_beside(page: PausePage, from: PauseItem, host: &dyn PauseHost) -> PauseItem {
    let (first, end) = if from.index() <= PauseItem::Defaults.index() {
        (
            PauseItem::Resume.index() as i32,
            PauseItem::Quit.index() as i32 + 1,
        )
    } else {
        (0, PauseItem::Defaults.index() as i32 + 1)
    };
    let mut nearest = from;
    let line = item_place(from, host).y;
    let mut least = SCREEN_LINES as i32;
    if page == PausePage::First {
        for item in first..end {
            let Some(candidate) = PauseItem::from_u8(item as u8) else {
                continue;
            };
            let away = if offers(page, candidate, host) {
                (item_place(candidate, host).y - line).abs()
            } else {
                SCREEN_LINES as i32
            };
            if away < least {
                least = away;
                nearest = candidate;
            }
        }
    }
    nearest
}

/// Where the hand goes from an item in one of the `PAUSE_` directions.
pub fn next(
    page: PausePage,
    from: PauseItem,
    way: u8,
    host: &dyn PauseHost,
) -> PauseItem {
    if !offers(page, from, host) {
        return from;
    }
    if way & (PAUSE_UP | PAUSE_DOWN) != 0 {
        next_in_list(page, from, way & PAUSE_UP != 0, host)
    } else {
        nearest_beside(page, from, host)
    }
}

fn find_screen(wide: f32, high: f32) -> Screen {
    let middle = 4.0f32 / 3.0f32;
    let dot_shape = middle * SCREEN_LINES as f32 / SCREEN_WIDTH as f32;
    let mut screen = Screen::default();
    if wide >= high * middle {
        screen.dot_high = high / SCREEN_LINES as f32;
        screen.dot_wide = screen.dot_high * dot_shape;
    } else {
        screen.dot_wide = wide / SCREEN_WIDTH as f32;
        screen.dot_high = screen.dot_wide / dot_shape;
    }
    screen.left = ((wide - screen.dot_wide * SCREEN_WIDTH as f32) / 2.0).round();
    screen.top = ((high - screen.dot_high * SCREEN_LINES as f32) / 2.0).round();
    screen
}

/// The item at a place in the window, or `PauseItem::None`.
pub fn item_at(page: PausePage, x: f32, y: f32, host: &dyn PauseHost) -> PauseItem {
    let (wide, high) = host.window_size();
    let screen = find_screen(wide, high);
    if screen.dot_wide <= 0.0 || screen.dot_high <= 0.0 {
        return PauseItem::None;
    }
    let across = ((x - screen.left) / screen.dot_wide).floor() as i32;
    let down = ((y - screen.top) / screen.dot_high).floor() as i32;
    for item in PauseItem::ALL {
        if !offers(page, item, host) {
            continue;
        }
        let place = item_place(item, host);
        if across >= place.x - ART_HAND
            && across < place.x + place.wide
            && down >= place.y - place.above
            && down < place.y - place.above + place.high
        {
            return item;
        }
    }
    PauseItem::None
}

// ---- drawing ----

fn is_plain(text: &str) -> bool {
    text.bytes().all(|byte| byte > 0 && byte < 0x7F)
}

fn key_name(action: Action, host: &dyn PauseHost) -> String {
    let mut text = String::new();
    host.controls().name(action, &mut text);
    if is_plain(&text) && art_has_letters(&text) {
        return text;
    }
    if host.controls().controller() == NO_CONTROLLER {
        let key = host
            .controls()
            .bindings
            .keys
            .get(action.index())
            .copied()
            .unwrap_or(0);
        format!("Key {key}")
    } else {
        let control = u32::from(
            host.controls()
                .bindings
                .controls
                .get(action.index())
                .copied()
                .unwrap_or(0),
        );
        let mut number = 1u32;
        while control >> number != 0 {
            number += 1;
        }
        format!("No. {number}")
    }
}

fn shorten(text: &mut String) {
    const SHORTER: [(&str, &str); 8] = [
        ("Button ", "No. "),
        ("D-pad ", ""),
        ("D-Pad ", ""),
        ("DPad ", ""),
        ("Direction Pad ", ""),
        ("Directional Pad ", ""),
        ("Left ", "L "),
        ("Right ", "R "),
    ];
    const LAST_WORD: &str = " Button";
    let limit = KEY_LETTERS as usize;
    if text.len() > limit && text.ends_with(LAST_WORD) {
        let cut = text.len() - LAST_WORD.len();
        text.truncate(cut);
    }
    for (begins, as_) in SHORTER {
        if text.len() <= limit {
            break;
        }
        if let Some(rest) = text.strip_prefix(begins) {
            *text = format!("{as_}{rest}");
        }
    }
    if text.len() > limit {
        let mut cut = limit - 1;
        while cut > 0 && !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push('.');
    }
}

fn draw_row(
    screen: &mut ArtScreen,
    action: Action,
    shows: &PauseShows,
    host: &dyn PauseHost,
    data: &PauseData<'_>,
) {
    let item = PauseItem::from_action(action);
    let place = item_place(item, host);
    let mut key = key_name(action, host);
    shorten(&mut key);
    if shows.asks_for_key && shows.chosen == item {
        key.clear();
        key.push_str("...");
    }
    let (label, _) = item_words(item, host.language_japanese());
    art_text(
        screen,
        place.x,
        place.y,
        label,
        PauseColour::White,
        data,
    );
    art_text(
        screen,
        KEY_X,
        place.y,
        &key,
        PauseColour::White,
        data,
    );
}

fn draw_item(
    screen: &mut ArtScreen,
    item: PauseItem,
    shows: &PauseShows,
    host: &dyn PauseHost,
    data: &PauseData<'_>,
) {
    let place = item_place(item, host);
    let dim = item == PauseItem::Load && !host.quick_save_can_load();
    let label = if shows.asks_again == item {
        in_words(host, "Really?", "ほんとうに?")
    } else {
        item_words(item, host.language_japanese()).0
    };
    art_text(
        screen,
        place.x,
        place.y,
        label,
        if dim {
            PauseColour::Dim
        } else {
            PauseColour::White
        },
        data,
    );
}

fn draw_foot(
    screen: &mut ArtScreen,
    shows: &PauseShows,
    host: &dyn PauseHost,
    data: &PauseData<'_>,
) {
    const APART: i32 = 8;
    let japanese = host.language_japanese();
    let (_, chosen_says) = item_words(shows.chosen, japanese);
    let mut says = chosen_says;
    let mut stands = String::new();
    if shows.asks_for_key {
        says = if host.settings_has_window() {
            in_words(host, "Press a key or button", "キーかボタンをおしてください")
        } else {
            in_words(host, "Press a button", "ボタンをおしてください")
        };
    } else if shows.says != PauseWord::Nothing {
        says = says_words(shows.says, japanese);
    } else if shows.asks_again != PauseItem::None {
        says = in_words(host, "Choose it again to quit", "もういちどえらぶとやめます");
    } else if let Some(action) = shows.chosen.action() {
        stands = key_name(action, host);
    } else {
        stands = setting_stands(host, shows.chosen);
    }
    art_window(screen, &FOOT_BOX, u32::from(host.window_design()), data);
    let x = art_text_large(screen, FOOT_X, FOOT_Y, says, PauseColour::Large, data);
    art_text_large(
        screen,
        x + APART,
        FOOT_Y,
        &stands,
        if japanese {
            PauseColour::Large
        } else {
            PauseColour::Yellow
        },
        data,
    );
}

fn draw_first_page(
    screen: &mut ArtScreen,
    shows: &PauseShows,
    host: &dyn PauseHost,
    data: &PauseData<'_>,
) {
    let design = u32::from(host.window_design());
    if host.controls().can_change() {
        art_window(screen, &LIST_BOX, design, data);
        art_window(screen, &ROWS_BOX, design, data);
        for action in 0..crate::input::controls::ACTIONS {
            if let Some(action) = Action::from_u8(action as u8) {
                draw_row(screen, action, shows, host, data);
            }
        }
        draw_item(screen, PauseItem::Defaults, shows, host, data);
    } else {
        let box_ = short_box(host);
        art_window(screen, &box_, design, data);
    }
    for item in PauseItem::Resume.index()..=PauseItem::Quit.index() {
        if let Some(item) = PauseItem::from_u8(item as u8)
            && offers(PausePage::First, item, host)
        {
            draw_item(screen, item, shows, host, data);
        }
    }
    draw_foot(screen, shows, host, data);
}

fn draw_screen(
    screen: &mut ArtScreen,
    shows: &PauseShows,
    host: &dyn PauseHost,
    data: &PauseData<'_>,
) {
    art_clear(screen);
    if shows.page == PausePage::First {
        draw_first_page(screen, shows, host, data);
    } else {
        crate::pause::saved::saved_draw(screen, host.quick_save_game(), shows.page, host, data);
    }
    if offers(shows.page, shows.chosen, host) {
        let place = item_place(shows.chosen, host);
        art_hand(screen, place.x, place.y, data);
    }
}

// ---- over the picture ----

/// The scaled overlay image the pause screen lays over the picture.
#[derive(Clone, Debug, Default)]
pub struct PanelImage {
    image_wide: u32,
    image_high: u32,
    pixels: Vec<u32>,
    shown: ArtScreen,
    shown_at: Screen,
    visible: bool,
    corners: [f32; 6],
}

impl PanelImage {
    #[must_use]
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    #[must_use]
    pub fn image_width(&self) -> u32 {
        self.image_wide
    }

    #[must_use]
    pub fn image_height(&self) -> u32 {
        self.image_high
    }

    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    #[must_use]
    pub fn corners(&self) -> [f32; 6] {
        self.corners
    }

    #[must_use]
    pub fn shown_screen(&self) -> &ArtScreen {
        &self.shown
    }

    fn image_fits(&mut self, wide: u32, high: u32) -> bool {
        const STEP: u32 = 512;
        if wide > self.image_wide || high > self.image_high {
            let mut new_wide = wide.max(self.image_wide) + STEP - 1;
            let mut new_high = high.max(self.image_high) + STEP - 1;
            new_wide -= new_wide % STEP;
            new_high -= new_high % STEP;
            let Some(len) = (new_wide as usize).checked_mul(new_high as usize) else {
                return false;
            };
            self.pixels = vec![0; len];
            self.image_wide = new_wide;
            self.image_high = new_high;
            self.shown_at = Screen::default();
        }
        !self.pixels.is_empty()
    }

    fn enlarge(&mut self, screen: &ArtScreen, at: &Screen, wide: u32, high: u32) {
        self.pixels.fill(0);
        let stride = self.image_wide as usize;
        for y in 0..high {
            let row = ((y as f32 + 0.5) / at.dot_high) as u32;
            for x in 0..wide {
                let column = ((x as f32 + 0.5) / at.dot_wide) as u32;
                if row < SCREEN_LINES as u32 && column < SCREEN_WIDTH as u32 {
                    let value = screen.at(column as i32, row as i32);
                    if let Some(slot) = self.pixels.get_mut(y as usize * stride + x as usize) {
                        *slot = value;
                    }
                }
            }
        }
    }

    /// `panel_show`: draw the screen over the picture. Returns false when
    /// the window has no drawable size.
    pub fn show(
        &mut self,
        shows: &PauseShows,
        host: &mut dyn PauseHost,
        data: &PauseData<'_>,
    ) -> bool {
        let (width, height) = host.window_size();
        let at = find_screen(width, height);
        let wide = (at.dot_wide * SCREEN_WIDTH as f32).ceil() as u32;
        let high = (at.dot_high * SCREEN_LINES as f32).ceil() as u32;
        if wide == 0 || high == 0 || !self.image_fits(wide, high) {
            return false;
        }
        let mut drawn = ArtScreen::new();
        let before = host.language_show(host.language_wanted());
        draw_screen(&mut drawn, shows, host, data);
        host.language_show(before);
        if drawn != self.shown || at != self.shown_at {
            self.enlarge(&drawn, &at, wide, high);
            self.shown = drawn;
            self.shown_at = at;
        }
        self.corners = [
            at.left,
            at.top,
            at.left + self.image_wide as f32,
            at.top,
            at.left,
            at.top + self.image_high as f32,
        ];
        self.visible = true;
        true
    }

    /// `panel_hide`: take the screen away.
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pause::tests::MockHost;
    use crate::pause::{PauseItem, PausePage};

    #[test]
    fn offers_and_navigation_skip_unavailable_items() {
        let host = MockHost::default();
        assert!(offers(PausePage::First, PauseItem::Resume, &host));
        assert!(!offers(PausePage::First, PauseItem::Yes, &host));
        assert!(offers(PausePage::Save, PauseItem::Yes, &host));
        // With no title scene, Save and Title are offered.
        assert!(offers(PausePage::First, PauseItem::Save, &host));
        assert!(offers(PausePage::First, PauseItem::Title, &host));
        let mut title = MockHost {
            scene_title: true,
            ..MockHost::default()
        };
        assert!(!offers(PausePage::First, PauseItem::Save, &title));
        title.scene_title = false;
        assert!(offers(PausePage::First, PauseItem::Save, &title));
        // Up from Resume wraps to Quit; down goes to Save.
        assert_eq!(
            next(PausePage::First, PauseItem::Resume, PAUSE_DOWN, &host),
            PauseItem::Save
        );
        assert_eq!(
            next(PausePage::First, PauseItem::Resume, PAUSE_UP, &host),
            PauseItem::Quit
        );
    }

    #[test]
    fn item_at_uses_the_window_box_and_scaled_dots() {
        let host = MockHost::default();
        let place = item_place(PauseItem::Resume, &host);
        // 1024x768 is 4:3: each dot is 4 pixels, the screen starts at 0.
        assert_eq!(
            item_at(
                PausePage::First,
                (place.x as f32 + 1.0) * 4.0,
                (place.y as f32 + 1.0) * 4.0,
                &host
            ),
            PauseItem::Resume
        );
        assert_eq!(item_at(PausePage::First, 4000.0, 4000.0, &host), PauseItem::None);
    }

    #[test]
    fn shortening_follows_the_menu_key_rules() {
        let mut key = String::from("A Button");
        shorten(&mut key);
        assert_eq!(key, "A");
        let mut key = String::from("Direction Pad Up");
        shorten(&mut key);
        assert_eq!(key, "Up");
        let mut key = String::from("SomethingTooLong");
        shorten(&mut key);
        assert_eq!(key, "Someth.");
    }

    #[test]
    fn panel_image_enlarges_dots_and_hides() {
        let mut host = MockHost::default();
        let data = crate::pause::tests::empty_data();
        let mut image = PanelImage::default();
        let shows = PauseShows::default();
        assert!(image.show(&shows, &mut host, &data));
        assert!(image.is_visible());
        assert!(image.image_width() >= 1024);
        assert!(image.image_height() >= 768);
        assert_eq!(image.image_width() % 512, 0);
        assert_eq!(image.image_height() % 512, 0);
        assert_eq!(
            image.pixels().len(),
            image.image_width() as usize * image.image_height() as usize
        );
        assert_eq!(image.corners().len(), 6);
        image.hide();
        assert!(!image.is_visible());
    }
}
