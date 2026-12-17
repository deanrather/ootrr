use std::ops::RangeInclusive as Ri;

use crate::error::{Error as E, Res};
use crate::json::{self, Json};

const SHIPPED: &str = include_str!("../../../../data/flair_layout.json");

const SCREENS: [&str; 4] = ["play", "pause", "game_over", "the_end"];
const ICONS: [&str; 3] = ["randomness_icon", "difficulty_icon", "game_overs_icon"];
const NUMBERS: [&str; 3] = ["randomness", "difficulty", "game_overs"];
const PLAY_TIME: &str = "play_time";
const KEYS: [&str; 3] = ["x", "y", "size"];

const SIZES: Ri<f64> = 16.0..=400.0;
const SCREEN_HALF: (f64, f64) = (1920.0, 1080.0);
const ICON_BOX: (f64, f64) = (1.0, 1.0);
const NUMBER_BOX: (f64, f64) = (1.5, 0.7);
const PLAY_TIME_BOX: (f64, f64) = (2.42, 0.7);
const PLAY_MOVES: &[f64] = &[32.0, -28.0, -88.0];
const NO_MOVES: &[f64] = &[0.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) size: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Screen {
    pub(crate) icons: [Option<Place>; 3],
    pub(crate) numbers: [Option<Place>; 3],
    pub(crate) play_time: Option<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub(crate) play: Screen,
    pub(crate) pause: Screen,
    pub(crate) game_over: Screen,
    pub(crate) the_end: Screen,
}

fn fault(at: &str, what: &str) -> E {
    E::Msg(format!("flair layout: {at}: {what}"))
}

fn fields<'a>(at: &str, v: &'a Json) -> Res<&'a [(String, Json)]> {
    v.as_obj().ok_or_else(|| fault(at, &format!("expected an object, found {}", v.kind())))
}

fn place(at: &str, v: &Json, wh: (f64, f64), moves: &[f64]) -> Res<Place> {
    let mut got: [Option<f64>; 3] = [None; 3];
    for (key, n) in fields(at, v)? {
        let i: usize = KEYS.iter().position(|k| k == key).ok_or_else(|| fault(at, &format!("unknown key {key}")))?;
        got[i] = Some(n.as_f64().ok_or_else(|| fault(at, &format!("{key} is not a number")))?);
    }
    let [Some(x), Some(y), Some(size)] = got else {
        return Err(fault(at, "needs x, y and size"));
    };
    if !SIZES.contains(&size) {
        return Err(fault(at, &format!("size {size} is outside {}..{}", SIZES.start(), SIZES.end())));
    }
    let (w, half_h): (f64, f64) = (size * wh.0, size * wh.1 / 2.0);
    if x < -SCREEN_HALF.0 || x + w > SCREEN_HALF.0 || moves.iter().any(|m| (y + m).abs() + half_h > SCREEN_HALF.1) {
        return Err(fault(at, "leaves the screen"));
    }
    Ok(Place { x: x as f32, y: y as f32, size: size as f32 })
}

fn screen(name: &str, v: &Json) -> Res<Screen> {
    let play: bool = name == SCREENS[0];
    let moves: &[f64] = if play { PLAY_MOVES } else { NO_MOVES };
    let mut out: Screen = Screen::default();
    for (piece, v) in fields(name, v)? {
        let at: String = format!("{name} {piece}");
        if let Some(i) = ICONS.iter().position(|p| p == piece) {
            out.icons[i] = Some(place(&at, v, ICON_BOX, moves)?);
        } else if let Some(i) = NUMBERS.iter().position(|p| p == piece) {
            out.numbers[i] = Some(place(&at, v, NUMBER_BOX, moves)?);
        } else if piece != PLAY_TIME {
            return Err(fault(&at, "unknown piece"));
        } else if play {
            return Err(fault(&at, "this screen has no play time"));
        } else {
            out.play_time = Some(place(&at, v, PLAY_TIME_BOX, moves)?);
        }
    }
    Ok(out)
}

pub fn parse(text: &str) -> Res<Layout> {
    let doc: Json = json::parse(text)?;
    let mut got: [Option<Screen>; 4] = [None; 4];
    for (name, v) in fields("file", &doc)? {
        let i: usize = SCREENS.iter().position(|s| s == name).ok_or_else(|| fault(name, "unknown screen"))?;
        got[i] = Some(screen(name, v)?);
    }
    let [Some(play), Some(pause), game_over, the_end] = got else {
        let missing: &str = if got[0].is_none() { SCREENS[0] } else { SCREENS[1] };
        return Err(fault(missing, "this screen is required"));
    };
    Ok(Layout { play, pause, game_over: game_over.unwrap_or(pause), the_end: the_end.unwrap_or(pause) })
}

pub fn shipped() -> Res<Layout> {
    parse(SHIPPED)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAUSE: &str = r#""pause": {"randomness": {"x": 1316, "y": 905, "size": 56}}"#;

    fn at(x: f32, y: f32, size: f32) -> Option<Place> {
        Some(Place { x, y, size })
    }

    fn refusal(text: &str) -> String {
        parse(text).expect_err(&format!("a wrong layout was accepted: {text}")).to_string()
    }

    fn with_piece(screen: &str, piece: &str, v: &str) -> String {
        let other: &str = if screen == "play" { PAUSE } else { r#""play": {}"# };
        let pause: &str = if screen == "game_over" || screen == "the_end" { r#", "pause": {}"# } else { "" };
        format!(r#"{{{other}{pause}, "{screen}": {{"{piece}": {v}}}}}"#)
    }

    #[test]
    fn feat_the_shipped_layout_holds_the_places_flair_always_had() {
        let play: Screen = Screen {
            icons: [at(-1747.0, 796.0, 48.0), at(-1557.0, 796.0, 48.0), at(-1367.0, 796.0, 48.0)],
            numbers: [at(-1685.0, 796.0, 52.0), at(-1495.0, 796.0, 52.0), at(-1305.0, 796.0, 52.0)],
            play_time: None,
        };
        let pause: Screen = Screen {
            icons: [at(1242.0, 905.0, 60.0), at(1452.0, 905.0, 60.0), at(1662.0, 905.0, 60.0)],
            numbers: [at(1316.0, 905.0, 56.0), at(1526.0, 905.0, 56.0), at(1736.0, 905.0, 56.0)],
            play_time: at(960.0, 920.0, 52.0),
        };
        assert_eq!(shipped().unwrap(), Layout { play, pause, game_over: pause, the_end: pause });
    }

    #[test]
    fn feat_game_over_and_the_end_follow_pause_unless_they_have_their_own_places() {
        let linked: Layout = parse(&format!(r#"{{"play": {{}}, {PAUSE}}}"#)).unwrap();
        assert_eq!(linked.pause.numbers[0], at(1316.0, 905.0, 56.0));
        assert_eq!((linked.game_over, linked.the_end), (linked.pause, linked.pause));
        for own in ["game_over", "the_end"] {
            let l: Layout = parse(&format!(r#"{{"play": {{}}, {PAUSE}, "{own}": {{"play_time": {{"x": 1, "y": 2.5, "size": 16}}}}}}"#)).unwrap();
            let want: Screen = Screen { play_time: at(1.0, 2.5, 16.0), ..Screen::default() };
            let (mine, other): (Screen, Screen) = if own == "game_over" { (l.game_over, l.the_end) } else { (l.the_end, l.game_over) };
            assert_eq!((mine, other), (want, l.pause), "{own}");
        }
    }

    #[test]
    fn feat_a_layout_with_a_wrong_name_or_value_is_refused_by_screen_and_piece() {
        let cases: [(String, &str); 13] = [
            (format!(r#"{{{PAUSE}}}"#), "play: this screen is required"),
            (r#"{"play": {}}"#.to_string(), "pause: this screen is required"),
            (format!(r#"{{"play": {{}}, {PAUSE}, "title": {{}}}}"#), "title: unknown screen"),
            ("[]".to_string(), "file: expected an object, found array"),
            (r#"{"play": 3, "pause": {}}"#.to_string(), "play: expected an object, found number"),
            (with_piece("pause", "hearts", "{}"), "pause hearts: unknown piece"),
            (with_piece("play", "play_time", r#"{"x": 0, "y": 0, "size": 52}"#), "play play_time: this screen has no play time"),
            (with_piece("play", "difficulty", r#"{"x": 0, "y": 0, "size": 52, "w": 1}"#), "play difficulty: unknown key w"),
            (with_piece("pause", "difficulty", r#"{"x": 0, "size": 52}"#), "pause difficulty: needs x, y and size"),
            (with_piece("pause", "difficulty", r#"{"x": "0", "y": 0, "size": 52}"#), "pause difficulty: x is not a number"),
            (with_piece("the_end", "game_overs", r#"{"x": 0, "y": 0, "size": 15.9}"#), "the_end game_overs: size 15.9 is outside 16..400"),
            (with_piece("game_over", "randomness_icon", r#"{"x": 0, "y": 0, "size": 401}"#), "game_over randomness_icon: size 401 is outside 16..400"),
            (with_piece("pause", "play_time", "7"), "pause play_time: expected an object, found number"),
        ];
        for (text, want) in cases {
            assert_eq!(refusal(&text), format!("flair layout: {want}"), "{text}");
        }
        assert!(parse(&with_piece("pause", "difficulty", r#"{"x": 0, "x": 1, "y": 0, "size": 52}"#)).is_err());
    }

    #[test]
    fn feat_a_piece_may_touch_the_edge_of_the_screen_and_not_cross_it() {
        let rows: [(&str, &str, [f64; 2], [f64; 2]); 5] = [
            ("pause", "randomness_icon", [-1920.0, 1820.0], [-1030.0, 1030.0]),
            ("pause", "randomness", [-1920.0, 1770.0], [-1045.0, 1045.0]),
            ("the_end", "play_time", [-1920.0, 1678.0], [-1045.0, 1045.0]),
            ("play", "randomness_icon", [-1920.0, 1820.0], [-942.0, 998.0]),
            ("play", "randomness", [-1920.0, 1770.0], [-957.0, 1013.0]),
        ];
        for (screen, piece, xs, ys) in rows {
            let text = |x: f64, y: f64| with_piece(screen, piece, &format!(r#"{{"x": {x}, "y": {y}, "size": 100}}"#));
            for (i, out) in [-1.0, 1.0].into_iter().enumerate() {
                assert!(parse(&text(xs[i], 0.0)).is_ok(), "{screen} {piece} x {}", xs[i]);
                assert!(parse(&text(0.0, ys[i])).is_ok(), "{screen} {piece} y {}", ys[i]);
                for crossed in [text(xs[i] + out, 0.0), text(0.0, ys[i] + out)] {
                    assert_eq!(refusal(&crossed), format!("flair layout: {screen} {piece}: leaves the screen"), "{crossed}");
                }
            }
        }
    }
}
