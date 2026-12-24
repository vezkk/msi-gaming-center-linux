// SPDX-License-Identifier: MIT
//! `msi-gc` / `msi` — MSI Gaming Center Linux CLI library.

pub mod args;
pub mod commands;
pub mod state;

use args::{
    parse_args, usage, CliArgs, Command, FanSubcommand, LedSubcommand, EXIT_RUNTIME_ERROR,
    EXIT_SAFETY_REFUSED, EXIT_USAGE_ERROR,
};
use std::path::Path;
use std::process::Command as ProcessCommand;

/// Run the CLI with raw arguments. `friendly` is true for the `msi` frontend:
/// hardware commands are elevated automatically and write commands imply
/// `--allow-writes`.
pub fn run(raw_args: Vec<String>, friendly: bool) -> i32 {
    if raw_args.is_empty() {
        usage();
    }

    let mut parsed = match parse_args(raw_args.clone()) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("{err}");
            return EXIT_USAGE_ERROR;
        }
    };

    if friendly {
        if let Some(command) = parsed.command.as_ref() {
            if touches_hardware(command) && !parsed.dry_run {
                let needs_writes = writes_hardware(command);
                if !can_write_hardware() {
                    return elevate_and_run(&raw_args, needs_writes);
                }
                if needs_writes {
                    parsed.allow_writes = true;
                }
            }
        }
    }

    dispatch(&parsed)
}

fn dispatch(parsed: &CliArgs) -> i32 {
    match &parsed.command {
        Some(Command::Model) => commands::model::execute(parsed),
        Some(Command::Sensors) => commands::sensors::execute(parsed),
        Some(Command::FanCurves) => commands::fan_curves::execute(parsed),
        Some(Command::Profiles) => commands::profiles::execute(parsed),
        Some(Command::Games) => commands::games::execute(parsed),
        Some(Command::Led(sub)) => commands::led::execute(parsed, sub),
        Some(Command::Fan(sub)) => commands::fan::execute(parsed, sub),
        None => usage(),
    }
}

fn touches_hardware(command: &Command) -> bool {
    matches!(
        command,
        Command::Led(
            LedSubcommand::Status
                | LedSubcommand::Set
                | LedSubcommand::Off
                | LedSubcommand::On
                | LedSubcommand::Hdd(_)
                | LedSubcommand::Probe
                | LedSubcommand::Poke { .. }
        ) | Command::Fan(
            FanSubcommand::Detect
                | FanSubcommand::Tach
                | FanSubcommand::Regs
                | FanSubcommand::Apply
                | FanSubcommand::Restore
        )
    )
}

fn writes_hardware(command: &Command) -> bool {
    matches!(
        command,
        Command::Led(
            LedSubcommand::Set
                | LedSubcommand::Off
                | LedSubcommand::On
                | LedSubcommand::Hdd(_)
                | LedSubcommand::Poke { .. }
        ) | Command::Fan(FanSubcommand::Apply | FanSubcommand::Restore)
    )
}

fn can_write_hardware() -> bool {
    let Ok(text) = std::fs::read_to_string("/proc/self/status") else {
        return false;
    };
    let euid = text
        .lines()
        .find(|line| line.starts_with("Uid:"))
        .and_then(|line| line.split_whitespace().nth(2))
        .and_then(|value| value.parse::<u32>().ok());
    if euid == Some(0) {
        return true;
    }
    let cap_eff = text
        .lines()
        .find(|line| line.starts_with("CapEff:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|hex| u64::from_str_radix(hex.trim_start_matches("0x"), 16).ok())
        .unwrap_or(0);
    cap_eff & (1u64 << 17) != 0
}

fn elevate_and_run(raw_args: &[String], needs_writes: bool) -> i32 {
    let exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(err) => {
            eprintln!("msi: cannot locate own executable: {err}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    // Elevate the explicit backend next to this frontend: packaged Polkit rules
    // and the dev sudoers rule authorize msi-gc, not the friendly wrapper.
    let sibling = exe.with_file_name("msi-gc");
    let backend = if sibling.is_file() { sibling } else { exe };
    let mut args: Vec<String> = raw_args.to_vec();
    if needs_writes && !raw_args.iter().any(|arg| arg == "--allow-writes") {
        args.push("--allow-writes".to_string());
    }

    let packaged = backend.starts_with("/usr/bin") && Path::new("/usr/bin/msi-gc").is_file();
    let status = if packaged && pkexec_available() {
        ProcessCommand::new(PKEXEC)
            .arg("/usr/bin/msi-gc")
            .args(&args)
            .status()
    } else {
        ProcessCommand::new(SUDO).arg(&backend).args(&args).status()
    };

    match status {
        Ok(status) => status.code().unwrap_or(EXIT_RUNTIME_ERROR),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("msi: cannot elevate privileges: sudo/pkexec not found");
            EXIT_SAFETY_REFUSED
        }
        Err(err) => {
            eprintln!("msi: cannot elevate privileges: {err}");
            EXIT_RUNTIME_ERROR
        }
    }
}

const SUDO: &str = "/usr/bin/sudo";
const PKEXEC: &str = "/usr/bin/pkexec";

fn pkexec_available() -> bool {
    Path::new(PKEXEC).is_file()
}

#[cfg(test)]
mod tests {
    use super::args::parse_args;
    use super::state::*;
    use super::{touches_hardware, writes_hardware};
    use crate::args::{Command, FanSubcommand, LedSubcommand};
    use msi_gc_core::fanconfig;
    use msi_gc_fan as fan;
    use msi_gc_superio as sio;

    #[test]
    fn led_state_parse_roundtrip() {
        assert_eq!(
            parse_led_state_text("rgb=ff0000\nmode=2\n"),
            Some(((255, 0, 0), 2))
        );
        assert_eq!(
            parse_led_state_text("rgb=00ff00\nmode=0\n"),
            Some(((0, 255, 0), 0))
        );
        assert_eq!(parse_led_state_text("garbage"), None);
        assert_eq!(parse_led_state_text("rgb=zzzzzz\nmode=0\n"), None);
        assert_eq!(parse_led_state_text("rgb=00ff00\nmode=9\n"), None);
    }

    #[test]
    fn led_status_format_matches_spec() {
        let sio_st = sio::SioLedStatus {
            engine_enabled: true,
            sw_control: true,
            output_enabled: true,
            mode: 0,
            color: (0x40, 0x00, 0x00),
            hdd_led_enabled: true,
            reg0: 0xa8,
            reg22: 0x00,
        };
        assert_eq!(
            format_superio_status(&sio_st),
            "bus=superio rgb_on=true mode=0 rgb=400000 hdd_on=true reg0=0xa8 reg22=0x00\n"
        );

        assert_eq!(
            format_hid_status((0x40, 0x00, 0x00), 0, true),
            "bus=hid rgb_on=true mode=0 rgb=400000 hdd_on=true\n"
        );
    }

    #[test]
    fn test_fan_curve_presets_and_custom_serialization() {
        let balanced = fan::preset_balanced();
        assert_eq!(balanced.knob_mode, "Balanced");
        assert_eq!(balanced.points.len(), 7);

        let json = balanced.to_json().unwrap();
        assert!(json.contains("\"knob_mode\": \"Balanced\""));
        let recovered = fanconfig::FanCurve::from_json(&json).unwrap();
        assert_eq!(balanced, recovered);

        let custom_pts = fan::parse_custom_points("30:20,50:40,70:60,85:85,95:100").unwrap();
        assert_eq!(custom_pts.len(), 5);
        let eval_duty = fan::duty_for_temp(&custom_pts, 60);
        assert_eq!(eval_duty, 50);
    }

    #[test]
    fn test_args_parsing() {
        let args = parse_args(vec!["model".into(), "--json".into()]).unwrap();
        assert!(args.format_json);

        let args = parse_args(vec![
            "led".into(),
            "set".into(),
            "--rgb=ff00aa".into(),
            "--bus=superio".into(),
            "--mode=2".into(),
            "--dry-run".into(),
        ])
        .unwrap();
        assert_eq!(args.rgb, Some((255, 0, 170)));
        assert_eq!(args.bus, "superio");
        assert_eq!(args.mode, Some(2));
        assert!(args.dry_run);
    }

    #[test]
    fn hardware_command_classification() {
        let set = Command::Led(LedSubcommand::Set);
        assert!(touches_hardware(&set));
        assert!(writes_hardware(&set));

        let status = Command::Led(LedSubcommand::Status);
        assert!(touches_hardware(&status));
        assert!(!writes_hardware(&status));

        let tach = Command::Fan(FanSubcommand::Tach);
        assert!(touches_hardware(&tach));
        assert!(!writes_hardware(&tach));

        let apply = Command::Fan(FanSubcommand::Apply);
        assert!(touches_hardware(&apply));
        assert!(writes_hardware(&apply));

        assert!(!touches_hardware(&Command::Model));
    }
}
