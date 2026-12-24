// SPDX-License-Identifier: MIT
//! Typed CLI argument definitions and parser for `msi-gc` / `msi`.

use std::io::Write;
use std::path::PathBuf;

pub const EXIT_SUCCESS: i32 = 0;
pub const EXIT_RUNTIME_ERROR: i32 = 1;
pub const EXIT_USAGE_ERROR: i32 = 2;
pub const EXIT_SAFETY_REFUSED: i32 = 3;

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum LedSubcommand {
    List,
    Status,
    Set,
    Off,
    On,
    Hdd(bool),
    Probe,
    Poke { reg: u8, val: u8 },
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum FanSubcommand {
    Detect,
    Tach,
    Regs,
    Eval,
    Curve,
    Apply,
    Restore,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Command {
    Model,
    Sensors,
    FanCurves,
    Profiles,
    Games,
    Led(LedSubcommand),
    Fan(FanSubcommand),
}

#[derive(Debug, PartialEq, Eq, Clone, Default)]
pub struct CliArgs {
    pub command: Option<Command>,
    pub model_filter: Option<String>,
    pub allow_writes: bool,
    pub mode: Option<u8>,
    pub rgb: Option<(u8, u8, u8)>,
    pub bus: String,
    pub bus_explicit: bool,
    pub dry_run: bool,
    pub knob: String,
    pub name_type: String,
    pub channel: Option<u8>,
    pub flat: Option<u8>,
    pub custom_points_str: Option<String>,
    pub curve_file: Option<String>,
    pub preset_name: Option<String>,
    pub eval_temp: Option<i32>,
    pub format_json: bool,
}

pub fn usage() -> ! {
    eprintln!(
        "usage: msi-gc <model|sensors|fan-curves|profiles|games|led|fan> \
[--model=NAME] [--allow-writes] [--mode=N] [--rgb=RRGGBB] [--bus=superio|hid] \
[--dry-run] [--knob=NAME] [--name-type=T] [--channel=N] [--flat=N] \
[--custom-points=...] [--curve-file=...] [--preset=...] [--temp=N] [--json]\n\
       msi led <COLOR|on|off|hdd on|off>\n\
       msi hdd led <on|off>\n\
       msi fan <silent|balanced|performance|gaming|full speed>"
    );
    std::process::exit(EXIT_USAGE_ERROR);
}

pub fn parse_rgb(hex: &str) -> Result<(u8, u8, u8), String> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("bad --rgb (want RRGGBB hex)".to_string());
    }
    let v = u32::from_str_radix(h, 16).map_err(|e| e.to_string())?;
    Ok((
        ((v >> 16) & 0xFF) as u8,
        ((v >> 8) & 0xFF) as u8,
        (v & 0xFF) as u8,
    ))
}

fn named_color(name: &str) -> Option<(u8, u8, u8)> {
    Some(match name {
        "black" => (0, 0, 0),
        "red" => (255, 0, 0),
        "green" | "lime" => (0, 255, 0),
        "blue" => (0, 0, 255),
        "white" => (255, 255, 255),
        "yellow" => (255, 255, 0),
        "cyan" | "aqua" => (0, 255, 255),
        "magenta" | "fuchsia" => (255, 0, 255),
        "orange" => (255, 165, 0),
        "purple" => (128, 0, 128),
        "pink" => (255, 192, 203),
        "gray" | "grey" => (128, 128, 128),
        "silver" => (192, 192, 192),
        "maroon" => (128, 0, 0),
        "olive" => (128, 128, 0),
        "navy" => (0, 0, 128),
        "teal" => (0, 128, 128),
        "violet" => (238, 130, 238),
        "indigo" => (75, 0, 130),
        "gold" => (255, 215, 0),
        "coral" => (255, 127, 80),
        "brown" => (165, 42, 42),
        "turquoise" => (64, 224, 208),
        "salmon" => (250, 128, 114),
        _ => return None,
    })
}

fn bad_color(text: &str) -> String {
    format!("bad color: {text} (want a color name, RRGGBB, #RRGGBB, or R,G,B)")
}

/// Parse a friendly color: name (`red`), hex (`#ff0000`, `ff0000`, `f00`),
/// or decimal triple (`255,0,0`).
pub fn parse_color(text: &str) -> Result<(u8, u8, u8), String> {
    let t = text.trim();
    if t.is_empty() {
        return Err(bad_color(text));
    }
    if let Some(rgb) = named_color(&t.to_ascii_lowercase()) {
        return Ok(rgb);
    }
    if t.contains(',') {
        let parts: Vec<&str> = t.split(',').map(str::trim).collect();
        if parts.len() != 3 {
            return Err(bad_color(text));
        }
        let mut vals = [0u8; 3];
        for (i, part) in parts.iter().enumerate() {
            vals[i] = part.parse::<u8>().map_err(|_| bad_color(text))?;
        }
        return Ok((vals[0], vals[1], vals[2]));
    }
    let hex = t
        .strip_prefix('#')
        .or_else(|| t.strip_prefix("0x"))
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return parse_rgb(hex);
    }
    if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        let nibble = |i: usize| {
            u8::from_str_radix(&hex[i..i + 1], 16)
                .unwrap_or(0)
                .saturating_mul(17)
        };
        return Ok((nibble(0), nibble(1), nibble(2)));
    }
    Err(bad_color(text))
}

pub fn parse_u8(text: &str, flag: &str) -> Result<u8, String> {
    let t = text
        .strip_prefix("0x")
        .or(text.strip_prefix("0X"))
        .unwrap_or(text);
    u8::from_str_radix(
        t,
        if text.starts_with("0x") || text.starts_with("0X") {
            16
        } else {
            10
        },
    )
    .map_err(|_| format!("bad {flag} (want 0x00-0xFF or 0-255)"))
}

pub fn normalize_fan_preset(input: &str) -> Result<String, String> {
    let key = input.trim().to_lowercase().replace(['-', '_'], " ");
    let key = key.split_whitespace().collect::<Vec<_>>().join(" ");
    let canonical = match key.as_str() {
        "silent" | "quiet" => "Silent",
        "balanced" | "balance" => "Balanced",
        "performance" | "perf" => "Performance",
        "gaming" | "oem gaming" => "Gaming",
        "full speed" | "fullspeed" | "full" | "max" | "maximum" => "FullSpeed",
        _ => {
            return Err(format!(
                "unknown fan preset: {input} (want silent|balanced|performance|gaming|full speed)"
            ))
        }
    };
    Ok(canonical.to_string())
}

fn no_extra(extra: &[String]) -> Result<(), String> {
    match extra.first() {
        Some(arg) => Err(format!("unexpected argument: {arg}")),
        None => Ok(()),
    }
}

fn parse_hdd_state(words: &[&str], flag: Option<bool>) -> Result<bool, String> {
    match words {
        [] => Ok(flag.unwrap_or(true)),
        [w] if w.eq_ignore_ascii_case("on") => Ok(true),
        [w] if w.eq_ignore_ascii_case("off") => Ok(false),
        [w, rest @ ..] if w.eq_ignore_ascii_case("on") || w.eq_ignore_ascii_case("off") => {
            Err(format!("unexpected argument: {}", rest[0]))
        }
        [w, ..] => Err(format!("bad hdd led state: {w} (want on|off)")),
    }
}

fn parse_led(
    parsed: &mut CliArgs,
    pos: &[String],
    hdd: Option<bool>,
    poke_reg: Option<u8>,
    poke_val: Option<u8>,
) -> Result<Command, String> {
    let Some(first) = pos.first() else {
        return Ok(Command::Led(LedSubcommand::List));
    };
    let words: Vec<&str> = pos.iter().map(String::as_str).collect();
    match first.to_lowercase().as_str() {
        "list" => {
            no_extra(&pos[1..])?;
            Ok(Command::Led(LedSubcommand::List))
        }
        "status" => {
            no_extra(&pos[1..])?;
            Ok(Command::Led(LedSubcommand::Status))
        }
        "probe" => {
            no_extra(&pos[1..])?;
            Ok(Command::Led(LedSubcommand::Probe))
        }
        "poke" => {
            no_extra(&pos[1..])?;
            let reg = poke_reg.ok_or_else(|| "led poke needs --reg=0xNN".to_string())?;
            let val = poke_val.ok_or_else(|| "led poke needs --val=0xNN".to_string())?;
            Ok(Command::Led(LedSubcommand::Poke { reg, val }))
        }
        "on" => {
            no_extra(&pos[1..])?;
            Ok(Command::Led(LedSubcommand::On))
        }
        "off" => {
            no_extra(&pos[1..])?;
            Ok(Command::Led(LedSubcommand::Off))
        }
        "set" => {
            let extra = &pos[1..];
            if parsed.rgb.is_none() {
                let Some(tok) = extra.first() else {
                    return Err(
                        "led set needs a color (e.g. red or ff0000) or --rgb=RRGGBB".to_string()
                    );
                };
                parsed.rgb = Some(parse_color(tok)?);
                no_extra(&extra[1..])?;
            } else {
                no_extra(extra)?;
            }
            Ok(Command::Led(LedSubcommand::Set))
        }
        "hdd" => {
            let on = parse_hdd_state(&words[1..], hdd)?;
            Ok(Command::Led(LedSubcommand::Hdd(on)))
        }
        _ => {
            if parsed.rgb.is_some() {
                return Err(format!("unexpected argument: {first}"));
            }
            let rgb = parse_color(first).map_err(|e| format!("unknown led command or {e}"))?;
            parsed.rgb = Some(rgb);
            no_extra(&pos[1..])?;
            Ok(Command::Led(LedSubcommand::Set))
        }
    }
}

fn parse_fan(parsed: &mut CliArgs, pos: &[String]) -> Result<Command, String> {
    let Some(first) = pos.first() else {
        return Ok(Command::Fan(FanSubcommand::Detect));
    };
    match first.to_lowercase().as_str() {
        "detect" | "status" => {
            no_extra(&pos[1..])?;
            Ok(Command::Fan(FanSubcommand::Detect))
        }
        "tach" => {
            no_extra(&pos[1..])?;
            Ok(Command::Fan(FanSubcommand::Tach))
        }
        "regs" => {
            no_extra(&pos[1..])?;
            Ok(Command::Fan(FanSubcommand::Regs))
        }
        "eval" => {
            no_extra(&pos[1..])?;
            Ok(Command::Fan(FanSubcommand::Eval))
        }
        "curve" => {
            no_extra(&pos[1..])?;
            Ok(Command::Fan(FanSubcommand::Curve))
        }
        "restore" => {
            no_extra(&pos[1..])?;
            Ok(Command::Fan(FanSubcommand::Restore))
        }
        "apply" => {
            let extra = &pos[1..];
            if parsed.preset_name.is_none() {
                if !extra.is_empty() {
                    parsed.preset_name = Some(normalize_fan_preset(&extra.join(" "))?);
                }
            } else {
                no_extra(extra)?;
            }
            Ok(Command::Fan(FanSubcommand::Apply))
        }
        _ => {
            if parsed.preset_name.is_some() {
                return Err(format!("unexpected argument: {first}"));
            }
            parsed.preset_name = Some(normalize_fan_preset(&pos.join(" "))?);
            Ok(Command::Fan(FanSubcommand::Apply))
        }
    }
}

pub fn parse_args<I>(iter: I) -> Result<CliArgs, String>
where
    I: IntoIterator<Item = String>,
{
    let mut args = iter.into_iter();
    let cmd_str = match args.next() {
        Some(c) => c,
        None => return Err("missing command".to_string()),
    };

    let mut parsed = CliArgs {
        bus: "superio".to_string(),
        knob: "Gaming".to_string(),
        name_type: "Cpu".to_string(),
        ..Default::default()
    };

    let mut positionals: Vec<String> = Vec::new();
    let mut poke_reg: Option<u8> = None;
    let mut poke_val: Option<u8> = None;
    let mut hdd: Option<bool> = None;

    for a in args {
        if let Some(name) = a.strip_prefix("--model=") {
            parsed.model_filter = Some(name.to_string());
        } else if a == "--allow-writes" {
            parsed.allow_writes = true;
        } else if let Some(n) = a.strip_prefix("--mode=") {
            let m = n.parse::<u8>().map_err(|_| "bad --mode (0-255)")?;
            parsed.mode = Some(m);
        } else if let Some(hex_str) = a.strip_prefix("--rgb=") {
            parsed.rgb = Some(parse_rgb(hex_str)?);
        } else if let Some(b) = a.strip_prefix("--bus=") {
            if b != "hid" && b != "superio" {
                return Err("bad --bus (want hid|superio)".to_string());
            }
            parsed.bus = b.to_string();
            parsed.bus_explicit = true;
        } else if a == "--dry-run" {
            parsed.dry_run = true;
        } else if a == "--on" {
            hdd = Some(true);
        } else if a == "--off" {
            hdd = Some(false);
        } else if let Some(r) = a.strip_prefix("--reg=") {
            poke_reg = Some(parse_u8(r, "--reg")?);
        } else if let Some(v) = a.strip_prefix("--val=") {
            poke_val = Some(parse_u8(v, "--val")?);
        } else if let Some(k) = a.strip_prefix("--knob=") {
            parsed.knob = k.to_string();
        } else if let Some(t) = a.strip_prefix("--name-type=") {
            parsed.name_type = t.to_string();
        } else if let Some(c) = a.strip_prefix("--channel=") {
            let ch = c.parse::<u8>().map_err(|_| "bad --channel (0-7)")?;
            parsed.channel = Some(ch);
        } else if let Some(d) = a.strip_prefix("--flat=") {
            let fl = d.parse::<u8>().map_err(|_| "bad --flat (0-100)")?;
            if fl > 100 {
                return Err("bad --flat (0-100)".to_string());
            }
            parsed.flat = Some(fl);
        } else if let Some(p) = a.strip_prefix("--custom-points=") {
            parsed.custom_points_str = Some(p.to_string());
        } else if let Some(cf) = a.strip_prefix("--curve-file=") {
            parsed.curve_file = Some(cf.to_string());
        } else if let Some(pr) = a.strip_prefix("--preset=") {
            parsed.preset_name = Some(pr.to_string());
        } else if let Some(t) = a.strip_prefix("--temp=") {
            let te = t.parse::<i32>().map_err(|_| "bad --temp")?;
            parsed.eval_temp = Some(te);
        } else if a == "--json" || a == "--format=json" {
            parsed.format_json = true;
        } else if a.starts_with("--") {
            return Err(format!("unknown argument: {a}"));
        } else {
            positionals.push(a);
        }
    }

    let pos = positionals;
    let command = match cmd_str.to_lowercase().as_str() {
        "model" => {
            no_extra(&pos)?;
            Command::Model
        }
        "sensors" => {
            no_extra(&pos)?;
            Command::Sensors
        }
        "fan-curves" => {
            no_extra(&pos)?;
            Command::FanCurves
        }
        "profiles" => {
            no_extra(&pos)?;
            Command::Profiles
        }
        "games" => {
            no_extra(&pos)?;
            Command::Games
        }
        "led" => parse_led(&mut parsed, &pos, hdd, poke_reg, poke_val)?,
        "fan" => parse_fan(&mut parsed, &pos)?,
        "hdd" => {
            let words: Vec<&str> = if pos.first().is_some_and(|w| w.eq_ignore_ascii_case("led")) {
                pos[1..].iter().map(String::as_str).collect()
            } else {
                pos.iter().map(String::as_str).collect()
            };
            let on = parse_hdd_state(&words, hdd)?;
            Command::Led(LedSubcommand::Hdd(on))
        }
        other => return Err(format!("unknown command: {other}")),
    };

    parsed.command = Some(command);
    Ok(parsed)
}

pub fn fixture_path(name: &str) -> PathBuf {
    if let Ok(dir) = std::env::var("MSI_GC_FIXTURES_DIR") {
        let p = PathBuf::from(dir).join(name);
        if p.exists() {
            return p;
        }
    }
    for sys_dir in ["/usr/share/msi-gaming-center/fixtures", "/etc/msi-gc"] {
        let p = PathBuf::from(sys_dir).join(name);
        if p.exists() {
            return p;
        }
    }
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("../../fixtures");
    p.push(name);
    p
}

/// Serialize a value straight to `out`, without an intermediate String.
pub fn write_json<W: std::io::Write, T: serde::Serialize + ?Sized>(
    out: &mut W,
    value: &T,
) -> std::io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, value)?;
    out.write_all(b"\n")
}

/// Same as `write_json`, but writer errors never reach the caller.
pub fn write_json_ignoring_errors<W: std::io::Write, T: serde::Serialize + ?Sized>(
    out: &mut W,
    value: &T,
) -> std::io::Result<()> {
    let _ = write_json(out, value);
    Ok(())
}

/// Write pretty JSON plus a newline directly to stdout.
pub fn emit_json<T: serde::Serialize + ?Sized>(value: &T) {
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let _ = write_json_ignoring_errors(&mut out, value);
    let _ = out.flush();
}

/// Helper to print output to stdout, tolerating broken pipe.
pub fn emit(text: &str) {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::io::stdout());
    if out.write_all(text.as_bytes()).is_err() {
        return;
    }
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::{
        normalize_fan_preset, parse_args, parse_color, write_json, write_json_ignoring_errors,
        Command, FanSubcommand, LedSubcommand,
    };
    use std::io::{self, Write};

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("broken pipe"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("broken pipe"))
        }
    }

    #[test]
    fn write_json_emits_pretty_json_with_trailing_newline() {
        let value = serde_json::json!({"a": 1});
        let mut buffer = Vec::new();
        write_json(&mut buffer, &value).unwrap();
        assert_eq!(String::from_utf8(buffer).unwrap(), "{\n  \"a\": 1\n}\n");
    }

    #[test]
    fn json_output_ignores_writer_errors() {
        let value = serde_json::json!({"a": 1});
        let mut writer = FailingWriter;
        assert!(write_json_ignoring_errors(&mut writer, &value).is_ok());
    }

    #[test]
    fn parse_color_accepts_names_hex_and_triples() {
        assert_eq!(parse_color("RED"), Ok((255, 0, 0)));
        assert_eq!(parse_color("blue"), Ok((0, 0, 255)));
        assert_eq!(parse_color("#00ff00"), Ok((0, 255, 0)));
        assert_eq!(parse_color("ffaa00"), Ok((255, 170, 0)));
        assert_eq!(parse_color("#f00"), Ok((255, 0, 0)));
        assert_eq!(parse_color("255, 128, 0"), Ok((255, 128, 0)));
        assert!(parse_color("not-a-color").is_err());
        assert!(parse_color("300,0,0").is_err());
    }

    #[test]
    fn normalize_fan_preset_aliases() {
        assert_eq!(normalize_fan_preset("silent").unwrap(), "Silent");
        assert_eq!(normalize_fan_preset("GAMING").unwrap(), "Gaming");
        assert_eq!(normalize_fan_preset("full speed").unwrap(), "FullSpeed");
        assert_eq!(normalize_fan_preset("full-speed").unwrap(), "FullSpeed");
        assert_eq!(normalize_fan_preset("performance").unwrap(), "Performance");
        assert!(normalize_fan_preset("turbo").is_err());
    }

    #[test]
    fn friendly_led_color_shorthand() {
        let args = parse_args(vec!["led".into(), "RED".into()]).unwrap();
        assert_eq!(args.command, Some(Command::Led(LedSubcommand::Set)));
        assert_eq!(args.rgb, Some((255, 0, 0)));
        assert_eq!(args.bus, "superio");

        let args = parse_args(vec!["led".into(), "#123456".into(), "--dry-run".into()]).unwrap();
        assert_eq!(args.rgb, Some((0x12, 0x34, 0x56)));
        assert!(args.dry_run);
    }

    #[test]
    fn friendly_led_power_and_hdd_shorthand() {
        assert_eq!(
            parse_args(vec!["led".into(), "on".into()]).unwrap().command,
            Some(Command::Led(LedSubcommand::On))
        );
        assert_eq!(
            parse_args(vec!["led".into(), "off".into()])
                .unwrap()
                .command,
            Some(Command::Led(LedSubcommand::Off))
        );
        assert_eq!(
            parse_args(vec!["led".into(), "hdd".into(), "off".into()])
                .unwrap()
                .command,
            Some(Command::Led(LedSubcommand::Hdd(false)))
        );
        assert_eq!(
            parse_args(vec!["HDD".into(), "led".into(), "on".into()])
                .unwrap()
                .command,
            Some(Command::Led(LedSubcommand::Hdd(true)))
        );
    }

    #[test]
    fn friendly_fan_preset_shorthand() {
        let args = parse_args(vec!["fan".into(), "silent".into(), "--dry-run".into()]).unwrap();
        assert_eq!(args.command, Some(Command::Fan(FanSubcommand::Apply)));
        assert_eq!(args.preset_name.as_deref(), Some("Silent"));

        let args = parse_args(vec!["fan".into(), "gaming".into()]).unwrap();
        assert_eq!(args.preset_name.as_deref(), Some("Gaming"));

        let args = parse_args(vec!["fan".into(), "full".into(), "speed".into()]).unwrap();
        assert_eq!(args.command, Some(Command::Fan(FanSubcommand::Apply)));
        assert_eq!(args.preset_name.as_deref(), Some("FullSpeed"));
    }
}
