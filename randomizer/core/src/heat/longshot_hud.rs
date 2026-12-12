use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::error::Res;
use crate::heat::BadgeMode;

pub const API_VERSION: &str = "0.1";
pub const RUNTIME: &str = "js";
pub const ENTRY: &str = "src/heat_hud.tsx";
pub const SCORES_FILE: &str = "heat_scores.json";
pub const DICE_ICON_PATH: &str = "icons/dice.png";
pub const SKULL_ICON_PATH: &str = "icons/skull.png";
pub const PERMISSIONS: [&str; 2] = ["state.read", "ui.hud"];

pub const DICE_PNG: &[u8] = include_bytes!("assets/dice.png");
pub const SKULL_PNG: &[u8] = include_bytes!("assets/skull.png");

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
        r##"import {{ Box, Image, Text, mount, styles, useEffect, useGame, useState }} from "longshot/ui";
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

const s = styles({{
  strip: {{
    flexDirection: "column",
    alignItems: "end",
    gap: 6,
    margin: {{ top: 40 }},
  }},
  pill: {{
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    padding: {{ left: 7, right: 9, top: 4, bottom: 4 }},
    background: "#0c1016b8",
    border: 1,
    borderColor: "#ffffff26",
    borderRadius: 6,
  }},
  icon: {{
    size: {{ width: 22, height: 22 }},
  }},
  num: {{
    color: "#f5f7fa",
    fontSize: 20,
    fontWeight: "bold",
    fontVariantNumeric: "tabular",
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
  if (!st || st.loading) {{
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

  return (
    <Box style={{s.strip}}>
      <Box style={{s.pill}}>
        <Image src="{DICE_ICON_PATH}" fit="contain" style={{s.icon}} />
        <Text style={{s.num}}>{{String(scores.entropy)}}</Text>
      </Box>
      {{scores.heat > 0 ? (
        <Box style={{s.pill}}>
          <Image src="{SKULL_ICON_PATH}" fit="contain" style={{s.icon}} />
          <Text style={{s.num}}>{{String(scores.heat)}}</Text>
        </Box>
      ) : null}}
    </Box>
  );
}}

mount(<HeatHud />, {{
  surface: "hud",
  id: "ootrr-heat",
  title: "Heat & Entropy",
  region: "top-right",
  anchor: "end",
  margin: 10,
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
    fs::write(root.join(SKULL_ICON_PATH), SKULL_PNG)?;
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
        assert!(SKULL_PNG.len() > PNG_SIG.len());
        assert_eq!(&DICE_PNG[..8], &PNG_SIG);
        assert_eq!(&SKULL_PNG[..8], &PNG_SIG);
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
            let skull: Vec<u8> = fs::read(dir.join(SKULL_ICON_PATH)).unwrap();
            assert_eq!(dice, DICE_PNG);
            assert_eq!(skull, SKULL_PNG);

            let raw_scores: String = fs::read_to_string(dir.join(SCORES_FILE)).unwrap();
            let parsed: Json = json::parse(&raw_scores).unwrap();
            assert_eq!(parsed.get("mode").and_then(Json::as_str), Some(expected_mode));
            assert_eq!(parsed.get("entropy").and_then(Json::as_i64), Some(i64::from(entropy)));
            assert_eq!(parsed.get("heat").and_then(Json::as_i64), Some(i64::from(heat)));

            let tsx: String = fs::read_to_string(dir.join(ENTRY)).unwrap();
            assert!(tsx.contains("from \"longshot/ui\""));
            assert!(tsx.contains("from \"longshot/game\""));
            assert!(tsx.contains("from \"longshot/files\""));
            assert!(tsx.contains("OptionData.DisplayMode"));
            assert!(tsx.contains("ProMaster"));
            assert!(tsx.contains("hideWithGame: false"));
            assert!(tsx.contains("region: \"top-right\""));
            assert!(tsx.contains("scores.heat > 0"));
            assert!(tsx.contains(DICE_ICON_PATH));
            assert!(tsx.contains(SKULL_ICON_PATH));

            let _ = fs::remove_dir_all(&dir);
        }
    }
}
