// SPDX-License-Identifier: MIT
use std::process::Command;

#[test]
fn test_cli_model_command() {
    if !std::path::Path::new("/sys/class/dmi/id").exists() {
        return;
    }
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .arg("model")
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("vendor="));
    assert!(stdout.contains("product="));
}

#[test]
fn test_cli_model_json() {
    if !std::path::Path::new("/sys/class/dmi/id").exists() {
        return;
    }
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["model", "--json"])
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"vendor\""));
    assert!(stdout.contains("\"product\""));
}

#[test]
fn test_cli_sensors_command() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .arg("sensors")
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
}

#[test]
fn test_cli_fan_curves_json() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["fan-curves", "--model=B908", "--json"])
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("B908"));
}

#[test]
fn test_cli_profiles_json() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["profiles", "--json"])
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"settings\""));
    assert!(stdout.contains("\"modes\""));
}

#[test]
fn test_cli_games_json() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["games", "--json"])
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"name\""));
    assert!(stdout.contains("\"exe\""));
}

#[test]
fn test_cli_fan_eval() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["fan", "eval", "--temp=65", "--preset=Balanced", "--json"])
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"temperature\":65"));
    assert!(stdout.contains("\"duty\":50"));
}

#[test]
fn test_cli_fan_curve_preset() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["fan", "curve", "--preset=Silent", "--json"])
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("normalized_7_points"));
}

#[test]
fn test_cli_led_set_dry_run() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args([
            "led",
            "set",
            "--bus=superio",
            "--rgb=ff2200",
            "--mode=1",
            "--dry-run",
        ])
        .output()
        .expect("failed to execute msi-gc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("dry-run superio set"));
}

#[test]
fn test_cli_bad_args_exit_code_2() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["led", "set", "--rgb=badhex"])
        .output()
        .expect("failed to execute msi-gc");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn test_cli_fan_thermal_safety_refused() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["fan", "apply", "--custom-points=30:0,100:10", "--dry-run"])
        .output()
        .expect("failed to execute msi-gc");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("thermal safety") || stderr.contains("refused"));
}

#[test]
fn test_cli_fan_status_alias() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi-gc"))
        .args(["fan", "status"])
        .output()
        .expect("failed to execute msi-gc");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("unknown fan subcommand: status"));
}

#[test]
fn test_msi_led_named_color_dry_run() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi"))
        .args(["led", "RED", "--dry-run"])
        .output()
        .expect("failed to execute msi");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("dry-run superio set"));
    assert!(stdout.contains("W(0xA01,02); W(0xA02,ff)"));
    assert!(stdout.contains("W(0xA01,04); W(0xA02,00)"));
}

#[test]
fn test_msi_led_on_off_dry_run() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi"))
        .args(["led", "off", "--dry-run"])
        .output()
        .expect("failed to execute msi");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("dry-run superio led off"));

    let output = Command::new(env!("CARGO_BIN_EXE_msi"))
        .args(["led", "on", "--dry-run"])
        .output()
        .expect("failed to execute msi");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("dry-run superio led on"));
}

#[test]
fn test_msi_hdd_led_dry_run() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi"))
        .args(["HDD", "led", "off", "--dry-run"])
        .output()
        .expect("failed to execute msi");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("dry-run hdd off"));
}

#[test]
fn test_msi_fan_presets_dry_run() {
    for (args, expected) in [
        (vec!["fan", "silent", "--dry-run"], "Silent"),
        (vec!["fan", "gaming", "--dry-run"], "Gaming"),
        (vec!["fan", "full", "speed", "--dry-run"], "FullSpeed"),
        (vec!["fan", "full-speed", "--dry-run"], "FullSpeed"),
        (vec!["fan", "balanced", "--dry-run"], "Balanced"),
        (vec!["fan", "performance", "--dry-run"], "Performance"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_msi"))
            .args(args)
            .output()
            .expect("failed to execute msi");
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("dry-run fan apply"), "stdout={stdout}");
        assert!(stdout.contains(expected), "stdout={stdout}");
    }
}

#[test]
fn test_msi_bad_color_exit_code_2() {
    let output = Command::new(env!("CARGO_BIN_EXE_msi"))
        .args(["led", "notacolor"])
        .output()
        .expect("failed to execute msi");
    assert_eq!(output.status.code(), Some(2));

    let output = Command::new(env!("CARGO_BIN_EXE_msi"))
        .args(["fan", "turbo"])
        .output()
        .expect("failed to execute msi");
    assert_eq!(output.status.code(), Some(2));
}
