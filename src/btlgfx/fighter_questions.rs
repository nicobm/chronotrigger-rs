//! `fighter_questions.c`: questions about where fighters stand, asked by
//! the battle's rules and by the display itself.

use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS, FigureHiding, FigureMotionState,
    FigurePicture,
};
use crate::btlgfx::fighter_boxes::{
    BoxesState, battle_gfx_find_box, battle_gfx_touches_obstacle,
};
use crate::btlgfx::numbers::{battle_gfx_angle_between, battle_gfx_sine_times};
use crate::btlgfx::ways::{Point, QUARTER_TURN, WaysData, WaysState, mover_place};

/// `PlaceQuestion`: what the rules ask about where fighters stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PlaceQuestion {
    #[default]
    NearestMember = 0,
    FarthestMember = 1,
    NearestEnemy = 2,
    FarthestEnemy = 3,
    FurtherThan32 = 4,
    OtherHeight = 5,
    Below = 6,
    ToTheRight = 7,
    WayClosed = 8,
    UpperHalf = 9,
    LowerHalf = 10,
    LeftPart = 11,
    RightPart = 12,
    FurtherThan48 = 13,
}

impl PlaceQuestion {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::NearestMember),
            1 => Some(Self::FarthestMember),
            2 => Some(Self::NearestEnemy),
            3 => Some(Self::FarthestEnemy),
            4 => Some(Self::FurtherThan32),
            5 => Some(Self::OtherHeight),
            6 => Some(Self::Below),
            7 => Some(Self::ToTheRight),
            8 => Some(Self::WayClosed),
            9 => Some(Self::UpperHalf),
            10 => Some(Self::LowerHalf),
            11 => Some(Self::LeftPart),
            12 => Some(Self::RightPart),
            13 => Some(Self::FurtherThan48),
            _ => None,
        }
    }
}

/// `PlaceAsked`: the question and its answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceAsked {
    pub question: PlaceQuestion,
    pub asker: u8,
    pub other: u8,
    pub answer: bool,
    pub found: u8,
}

/// The state that the place questions read and change.
pub struct QuestionContext<'a> {
    pub figures: &'a FigureMotionState,
    pub pictures: &'a [FigurePicture; FIGHTERS],
    pub ways: &'a WaysState,
    pub boxes: &'a mut BoxesState,
    pub data: &'a WaysData<'a>,
    pub fallen: &'a [bool; FIGHTERS],
    pub setup: u8,
}

fn square_of_distance(one: Point, other: Point) -> u16 {
    let across = i32::from(one.x) - i32::from(other.x);
    let down = i32::from(one.y) - i32::from(other.y);
    (across * across + down * down) as u16
}

/// `BattleGfxPlacesAreWithin`: whether two places are no more than so many
/// dots apart.
#[must_use]
pub fn battle_gfx_places_are_within(one: Point, other: Point, dots: u32) -> bool {
    u32::from(square_of_distance(one, other)) <= dots * dots
}

fn place_at(boxes: &BoxesState, fighter: usize) -> Point {
    boxes.box_places.get(fighter).copied().unwrap_or_default()
}

/// `BattleGfxIsWithin`: whether two fighters stand no more than so many
/// dots apart, by the places in `box_places`.
#[must_use]
pub fn battle_gfx_is_within(
    boxes: &BoxesState,
    one: usize,
    other: usize,
    dots: u32,
) -> bool {
    battle_gfx_places_are_within(
        place_at(boxes, one),
        place_at(boxes, other),
        dots,
    )
}

fn note_place(context: &mut QuestionContext<'_>, fighter: usize) {
    if fighter < FIGHTERS
        && let Some(mover) = context.ways.figure_mover(fighter)
        && let Some(place) = context.boxes.box_places.get_mut(fighter)
    {
        *place = mover_place(mover);
    }
}

fn can_be_found(context: &QuestionContext<'_>, fighter: usize) -> bool {
    context.figures.present.get(fighter).copied().unwrap_or(false)
        && context.figures.hiding.get(fighter).copied().unwrap_or_default()
            != FigureHiding::KeptBack
        && !context.fallen.get(fighter).copied().unwrap_or(false)
}

fn find_by_distance(
    context: &QuestionContext<'_>,
    asker: usize,
    first: usize,
    end: usize,
    furthest: bool,
    left_out: usize,
) -> u8 {
    let mut best: u16 = if furthest { 0 } else { 0xFFFF };
    let mut found = FIGHTER_NONE;
    let asker_place = place_at(context.boxes, asker);
    for n in first..end.max(first) {
        if n == left_out || !can_be_found(context, n) {
            continue;
        }
        let distance = square_of_distance(asker_place, place_at(context.boxes, n));
        if if furthest {
            distance >= best
        } else {
            distance <= best
        } {
            best = distance;
            found = n as u8;
        }
    }
    found
}

/// `BattleGfxNearestMember`: which member is nearest to a fighter.
pub fn battle_gfx_nearest_member(context: &mut QuestionContext<'_>, fighter: usize) -> u8 {
    note_place(context, fighter);
    find_by_distance(context, fighter, 0, MEMBERS, false, usize::from(FIGHTER_NONE))
}

/// `BattleGfxNearestEnemy`: which enemy is nearest to a fighter, but not
/// himself.
pub fn battle_gfx_nearest_enemy(context: &mut QuestionContext<'_>, fighter: usize) -> u8 {
    note_place(context, fighter);
    find_by_distance(context, fighter, FIRST_ENEMY, FIGHTERS, false, fighter)
}

fn way_is_closed(context: &mut QuestionContext<'_>, asker: usize, other: usize) -> bool {
    const NEAR_ENOUGH: u32 = 32;
    const FIELD_ACROSS: i32 = 256;
    let from = place_at(context.boxes, asker);
    let to = place_at(context.boxes, other);
    let angle = battle_gfx_angle_between(from, to, context.data.quarter_directions);
    let speed = context.figures.usual_speed.get(asker).copied().unwrap_or(0);
    let step = if speed != 0 { i32::from(speed) } else { 1 };
    let mut closed = false;
    context.boxes.ground_free = false;
    let mut length = step;
    while length < 2 * FIELD_ACROSS {
        let place = Point {
            x: (i32::from(from.x)
                + i32::from(battle_gfx_sine_times(
                    angle.wrapping_add(QUARTER_TURN),
                    length,
                    context.data.fine_sine_table,
                ))) as i16,
            y: (i32::from(from.y)
                + i32::from(battle_gfx_sine_times(
                    angle,
                    length,
                    context.data.fine_sine_table,
                ))) as i16,
        };
        if let Some(slot) = context.boxes.box_places.get_mut(asker) {
            *slot = place;
        }
        if battle_gfx_is_within(context.boxes, asker, other, NEAR_ENOUGH) {
            break;
        }
        battle_gfx_find_box(context.pictures, context.boxes, asker, context.setup);
        if battle_gfx_touches_obstacle(context.boxes, asker) {
            closed = true;
            break;
        }
        length += step;
    }
    if let Some(slot) = context.boxes.box_places.get_mut(asker) {
        *slot = from;
    }
    battle_gfx_find_box(context.pictures, context.boxes, asker, context.setup);
    closed
}

/// `BattleGfxAskPlaces`: answers the question in `place_asked` about where
/// fighters stand.
pub fn battle_gfx_ask_places(context: &mut QuestionContext<'_>, asked: &mut PlaceAsked) {
    const NEAR: u32 = 32;
    const LESS_NEAR: u32 = 48;
    const LOWER_HALF: i16 = 8 * 16;
    const LEFT_PART_END: i16 = 11 * 16;
    const RIGHT_PART: i16 = 5 * 16;
    let asker = usize::from(asked.asker);
    let other = usize::from(asked.other);
    asked.answer = false;
    asked.found = FIGHTER_NONE;
    if asker >= FIGHTERS {
        return;
    }
    note_place(context, asker);
    note_place(context, other);
    let own = place_at(context.boxes, asker);
    let his = if other < FIGHTERS {
        place_at(context.boxes, other)
    } else {
        own
    };
    match asked.question {
        PlaceQuestion::NearestMember => {
            asked.found = battle_gfx_nearest_member(context, asker);
        }
        PlaceQuestion::FarthestMember => {
            asked.found = find_by_distance(
                context,
                asker,
                0,
                MEMBERS,
                true,
                usize::from(FIGHTER_NONE),
            );
        }
        PlaceQuestion::NearestEnemy => {
            asked.found = battle_gfx_nearest_enemy(context, asker);
        }
        PlaceQuestion::FarthestEnemy => {
            asked.found = find_by_distance(
                context,
                asker,
                FIRST_ENEMY,
                FIGHTERS,
                true,
                usize::from(FIGHTER_NONE),
            );
        }
        PlaceQuestion::FurtherThan32 => {
            asked.answer = !battle_gfx_places_are_within(own, his, NEAR);
        }
        PlaceQuestion::FurtherThan48 => {
            asked.answer = !battle_gfx_places_are_within(own, his, LESS_NEAR);
        }
        PlaceQuestion::OtherHeight => {
            let own_y = i32::from(own.y);
            let his_y = i32::from(his.y);
            asked.answer = own_y - his_y > NEAR as i32 || his_y - own_y > NEAR as i32;
        }
        PlaceQuestion::Below => asked.answer = own.y >= his.y,
        PlaceQuestion::ToTheRight => asked.answer = own.x >= his.x,
        PlaceQuestion::WayClosed => {
            asked.answer = other < FIGHTERS && way_is_closed(context, asker, other);
        }
        PlaceQuestion::UpperHalf => asked.answer = own.y < LOWER_HALF,
        PlaceQuestion::LowerHalf => asked.answer = own.y >= LOWER_HALF,
        PlaceQuestion::LeftPart => asked.answer = own.x < LEFT_PART_END,
        PlaceQuestion::RightPart => asked.answer = own.x >= RIGHT_PART,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigureMotionState;
    use crate::btlgfx::ways::Mover;
    use crate::data::tables::field::QUARTER_STEPS;

    fn fixture<'a>(
        figures: &'a FigureMotionState,
        pictures: &'a [FigurePicture; FIGHTERS],
        ways: &'a WaysState,
        boxes: &'a mut BoxesState,
        data: &'a WaysData<'a>,
        fallen: &'a [bool; FIGHTERS],
    ) -> QuestionContext<'a> {
        QuestionContext {
            figures,
            pictures,
            ways,
            boxes,
            data,
            fallen,
            setup: 0,
        }
    }

    #[test]
    fn distances_nearest_farthest_and_regions_work() {
        let mut figures = FigureMotionState {
            present: [true; FIGHTERS],
            ..FigureMotionState::default()
        };
        figures.usual_speed[0] = 4;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        for picture in pictures.iter_mut() {
            picture.half_width = 4;
            picture.box_height = 4;
        }
        let mut ways = WaysState::default();
        let positions = [
            Point { x: 20, y: 20 },
            Point { x: 100, y: 100 },
            Point { x: 80, y: 80 },
            Point { x: 220, y: 200 },
            Point { x: 200, y: 60 },
            Point { x: 60, y: 200 },
            Point { x: 100, y: 100 },
            Point { x: 120, y: 120 },
            Point { x: 40, y: 40 },
            Point { x: 180, y: 180 },
            Point { x: 0, y: 0 },
        ];
        for (index, place) in positions.iter().enumerate() {
            ways.movers[index] = Mover {
                x: place.x,
                y: place.y,
                ..Mover::default()
            };
        }
        let mut boxes = BoxesState {
            box_places: positions,
            ..BoxesState::default()
        };
        let fine = vec![0u8; 1024];
        let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        for line in quarter.iter_mut() {
            for slot in line.iter_mut() {
                *slot = 0;
            }
        }
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut fallen = [false; FIGHTERS];
        fallen[2] = true;
        let mut context = fixture(&figures, &pictures, &ways, &mut boxes, &data, &fallen);
        let mut asked = PlaceAsked {
            question: PlaceQuestion::NearestMember,
            asker: 5,
            other: 0,
            ..PlaceAsked::default()
        };
        battle_gfx_ask_places(&mut context, &mut asked);
        assert_eq!(asked.found, 1);
        asked.question = PlaceQuestion::FarthestMember;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert_eq!(asked.found, 0);
        asked.question = PlaceQuestion::NearestEnemy;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert_eq!(asked.found, 7);
        asked.question = PlaceQuestion::FarthestEnemy;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert_eq!(asked.found, 10);
        asked.question = PlaceQuestion::FurtherThan32;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(asked.answer);
        asked.asker = 0;
        asked.other = 10;
        asked.question = PlaceQuestion::FurtherThan48;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(!asked.answer);
        asked.asker = 5;
        asked.other = 0;
        asked.question = PlaceQuestion::OtherHeight;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(asked.answer);
        asked.question = PlaceQuestion::Below;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(asked.answer);
        asked.question = PlaceQuestion::ToTheRight;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(asked.answer);
        asked.asker = 0;
        asked.question = PlaceQuestion::UpperHalf;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(asked.answer);
        asked.question = PlaceQuestion::LowerHalf;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(!asked.answer);
        asked.question = PlaceQuestion::LeftPart;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(asked.answer);
        asked.question = PlaceQuestion::RightPart;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(!asked.answer);
        asked.asker = 1;
        asked.question = PlaceQuestion::RightPart;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(asked.answer);
    }

    #[test]
    fn closed_way_stops_at_obstacles() {
        let mut figures = FigureMotionState {
            present: [true; FIGHTERS],
            ..FigureMotionState::default()
        };
        figures.usual_speed[0] = 8;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        for picture in pictures.iter_mut() {
            picture.half_width = 4;
            picture.box_height = 4;
        }
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 20,
            y: 20,
            ..Mover::default()
        };
        ways.movers[1] = Mover {
            x: 220,
            y: 20,
            ..Mover::default()
        };
        let mut boxes = BoxesState {
            box_places: {
                let mut places = [Point::default(); FIGHTERS];
                places[0] = Point { x: 20, y: 20 };
                places[1] = Point { x: 220, y: 20 };
                places
            },
            ..BoxesState::default()
        };
        let fine = vec![0u8; 1024];
        let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        for line in quarter.iter_mut() {
            for slot in line.iter_mut() {
                *slot = 0;
            }
        }
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let fallen = [false; FIGHTERS];
        let mut context = fixture(&figures, &pictures, &ways, &mut boxes, &data, &fallen);
        let mut asked = PlaceAsked {
            question: PlaceQuestion::WayClosed,
            asker: 0,
            other: 1,
            ..PlaceAsked::default()
        };
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(!asked.answer);
        assert_eq!(context.boxes.box_places[0], Point { x: 20, y: 20 });
        context.boxes.ground_map[17] = 0x40;
        battle_gfx_ask_places(&mut context, &mut asked);
        assert!(asked.answer);
    }
}
