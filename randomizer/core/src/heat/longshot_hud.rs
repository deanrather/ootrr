use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::error::Res;
use crate::heat::BadgeMode;

pub const API_VERSION: &str = "0.1";
pub const RUNTIME: &str = "js";
pub const ENTRY: &str = "src/heat_hud.tsx";
pub const SCORES_FILE: &str = "heat_scores.json";
pub const DICE_ICON_PATH: &str = "icons/dice.png";
pub const FLAME_ICON_PATH: &str = "icons/flame.png";
pub const PERMISSIONS: [&str; 2] = ["state.read", "ui.hud"];

pub const DICE_PNG: &[u8] = include_bytes!("assets/dice.png");
pub const FLAME_PNG: &[u8] = include_bytes!("assets/flame.png");

pub fn scores_json(mode: BadgeMode, heat: u32, entropy: u32) -> String {
    format!(
        "{{\n  \"mode\": \"{}\",\n  \"entropy\": {},\n  \"heat\": {}\n}}\n",
        mode.as_str(),
        entropy,
        heat
    )
}

pub fn render_tsx(mode: BadgeMode, heat: u32, entropy: u32) -> String {
    let mode_str: &str = mode.as_str();
    format!(
        r##"import {{ Box, Canvas, mount, styles, useEffect, useGame, useState }} from "longshot/ui";
import files from "longshot/files";
import game from "longshot/game";

interface Scores {{
  mode: "hud" | "always";
  entropy: number;
  heat: number;
}}

const INITIAL: Scores = {{
  mode: "{mode_str}",
  entropy: {entropy},
  heat: {heat},
}};

const ICON = 24;
const GAP = 6;
const ROW_H = 30;
const ROW_GAP = 4;

const s = styles({{
  strip: {{
    padding: {{ top: 62, right: 24 }},
  }},
}});

function readDisplayMode(): string | null {{
  try {{
    return game.flags.enumValue("OptionData.DisplayMode");
  }} catch {{
    return null;
  }}
}}

function isVisible(mode: "hud" | "always"): boolean {{
  let st = null;
  try {{
    st = game.state();
  }} catch {{
    return false;
  }}
  if (!st) {{
    return false;
  }}
  if (st.mode !== "play" && st.mode !== "paused" && st.mode !== "movie") {{
    return false;
  }}
  if (mode === "always" || st.mode === "paused" || st.mode === "movie") {{
    return true;
  }}
  const dm = readDisplayMode();
  return dm !== "ProMaster";
}}

function parseScores(raw: unknown): Scores | null {{
  if (!raw || typeof raw !== "object") {{
    return null;
  }}
  const o = raw as Record<string, unknown>;
  const mode = o.mode === "always" ? "always" : o.mode === "hud" ? "hud" : null;
  if (!mode || typeof o.entropy !== "number" || typeof o.heat !== "number") {{
    return null;
  }}
  return {{ mode, entropy: Math.max(0, Math.round(o.entropy)), heat: Math.max(0, Math.round(o.heat)) }};
}}

function HeatHud() {{
  const [scores, setScores] = useState<Scores>(INITIAL);
  useEffect(() => {{
    let active = true;
    files
      .json("{SCORES_FILE}")
      .then((raw) => {{
        if (!active) return;
        const parsed = parseScores(raw);
        if (parsed) setScores(parsed);
      }})
      .catch(() => {{}});
    return () => {{
      active = false;
    }};
  }}, []);

  const show = useGame(() => isVisible(scores.mode));
  if (!show) {{
    return null;
  }}

  const showHeat = scores.heat > 0;
  const entText = String(scores.entropy);
  const heatText = String(scores.heat);
  const maxDigits = Math.max(entText.length, showHeat ? heatText.length : 0);
  const width = 2 + ICON + GAP + maxDigits * 14 + 6;
  const height = showHeat ? ROW_H * 2 + ROW_GAP : ROW_H;

  return (
    <Box style={{s.strip}}>
      <Canvas
        style={{{{ size: {{ width, height }} }}}}
        onDraw={{(d) => {{
          const drawRow = (y: number, icon: string, text: string) => {{
            d.image(icon, {{ x: 2, y: y + 3, w: ICON, h: ICON, fit: "contain" }});
            d.text(text, {{
              x: 2 + ICON + GAP,
              y: y + 2,
              color: "#ded4be",
              size: 22,
              weight: "bold",
              font: "game",
              tabular: true,
              align: "start",
              shadow: "#000000cc",
              shadowRing: true,
              shadowWidth: 1.5,
              dropShadow: {{ color: "#00000088", y: 1.5 }},
            }});
          }};
          drawRow(0, "{DICE_ICON_PATH}", entText);
          if (showHeat) {{
            drawRow(ROW_H + ROW_GAP, "{FLAME_ICON_PATH}", heatText);
          }}
        }}}}
      />
    </Box>
  );
}}

mount(<HeatHud />, {{
  surface: "hud",
  id: "ootrr-heat",
  title: "Heat & Entropy",
  region: "top-right",
  anchor: "end",
  margin: 0,
  hideWithGame: false,
}});
"##
    )
}

pub fn emit(root: &P, mode: BadgeMode, heat: u32, entropy: u32) -> Res<bool> {
    if !mode.is_on() {
        return Ok(false);
    }
    let icons_dir: PB = root.join("icons");
    fs::create_dir_all(&icons_dir)?;
    fs::write(root.join(DICE_ICON_PATH), DICE_PNG)?;
    fs::write(root.join(FLAME_ICON_PATH), FLAME_PNG)?;
    fs::write(root.join(SCORES_FILE), scores_json(mode, heat, entropy))?;
    let src_dir: PB = root.join("src");
    fs::create_dir_all(&src_dir)?;
    fs::write(root.join(ENTRY), render_tsx(mode, heat, entropy))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{self, Json};
    use std::time::{SystemTime as ST, UNIX_EPOCH};

    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

    fn temp_dir(tag: &str) -> PB {
        let nanos: u128 = ST::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir: PB = std::env::temp_dir().join(format!("ootrr-heat-hud-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn embedded_icons_have_valid_png_signature() {
        assert!(DICE_PNG.len() > PNG_SIG.len());
        assert!(FLAME_PNG.len() > PNG_SIG.len());
        assert_eq!(&DICE_PNG[..8], &PNG_SIG);
        assert_eq!(&FLAME_PNG[..8], &PNG_SIG);
    }

    #[test]
    fn emit_off_writes_zero_files() {
        let dir: PB = temp_dir("off");
        let wrote: bool = emit(&dir, BadgeMode::Off, 12, 47).unwrap();
        assert!(!wrote);
        let count: usize = fs::read_dir(&dir).unwrap().count();
        assert_eq!(count, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn emit_hud_and_always_write_icons_scores_and_tsx() {
        for (mode, expected_mode, heat, entropy) in [
            (BadgeMode::Hud, "hud", 5u32, 47u32),
            (BadgeMode::Always, "always", 0u32, 33u32),
        ] {
            let dir: PB = temp_dir(expected_mode);
            let wrote: bool = emit(&dir, mode, heat, entropy).unwrap();
            assert!(wrote);

            let dice: Vec<u8> = fs::read(dir.join(DICE_ICON_PATH)).unwrap();
            let flame: Vec<u8> = fs::read(dir.join(FLAME_ICON_PATH)).unwrap();
            assert_eq!(dice, DICE_PNG);
            assert_eq!(flame, FLAME_PNG);

            let raw_scores: String = fs::read_to_string(dir.join(SCORES_FILE)).unwrap();
            let parsed: Json = json::parse(&raw_scores).unwrap();
            assert_eq!(parsed.get("mode").and_then(Json::as_str), Some(expected_mode));
            assert_eq!(parsed.get("entropy").and_then(Json::as_i64), Some(i64::from(entropy)));
            assert_eq!(parsed.get("heat").and_then(Json::as_i64), Some(i64::from(heat)));

            let tsx: String = fs::read_to_string(dir.join(ENTRY)).unwrap();
            assert!(tsx.contains("from \"longshot/ui\""));
            assert!(tsx.contains("from \"longshot/game\""));
            assert!(tsx.contains("from \"longshot/files\""));
            assert!(tsx.contains("<Canvas"));
            assert!(tsx.contains("font: \"game\""));
            assert!(tsx.contains("color: \"#ded4be\""));
            assert!(tsx.contains("shadowRing: true"));
            assert!(tsx.contains("shadowWidth: 1.5"));
            assert!(tsx.contains("dropShadow: { color: \"#00000088\", y: 1.5 }"));
            assert!(tsx.contains("padding: { top: 62, right: 24 }"));
            assert!(tsx.contains("margin: 0"));
            assert!(!tsx.contains("background:"));
            assert!(!tsx.contains("border:"));
            assert!(tsx.contains("OptionData.DisplayMode"));
            assert!(tsx.contains("ProMaster"));
            assert!(tsx.contains("hideWithGame: false"));
            assert!(tsx.contains("region: \"top-right\""));
            assert!(tsx.contains("scores.heat > 0"));
            assert!(tsx.contains(DICE_ICON_PATH));
            assert!(tsx.contains(FLAME_ICON_PATH));

            let _ = fs::remove_dir_all(&dir);
        }
    }
}
