use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use crate::utils::privilege::tokio::Command;

use crate::{binary_exists, log_to_file};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemdUnit {
    pub name: String,
    pub unit_type: String, // "service", "timer", etc.
    pub state: String,     // "enabled", "disabled", "masked", "static"
    pub scope: String,     // "system" or "user"
    pub vendor_preset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutostartEntry {
    pub name: String,
    pub exec: String,
    pub comment: String,
    pub enabled: bool,
    pub file_path: String,
    pub icon: Option<String>,
}

/// List systemd unit files (both user and system)
#[tauri::command]
pub async fn list_systemd_units() -> Result<Vec<SystemdUnit>, String> {
    if !binary_exists("systemctl").await {
        return Err("systemctl is not available on this system".to_string());
    }

    let mut units = Vec::new();

    // System units
    let system_output = Command::new("systemctl")
        .args([
            "list-unit-files",
            "--type=service",
            "--no-pager",
            "--no-legend",
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to run systemctl: {e}"))?;

    if system_output.status.success() {
        let stdout = String::from_utf8_lossy(&system_output.stdout).to_string();
        parse_unit_files(&stdout, "system", &mut units);
    }

    // User units
    let user_output = Command::new("systemctl")
        .args([
            "--user",
            "list-unit-files",
            "--type=service",
            "--no-pager",
            "--no-legend",
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to run systemctl --user: {e}"))?;

    if user_output.status.success() {
        let stdout = String::from_utf8_lossy(&user_output.stdout).to_string();
        parse_unit_files(&stdout, "user", &mut units);
    }

    Ok(units)
}

fn parse_unit_files(output: &str, scope: &str, units: &mut Vec<SystemdUnit>) {
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }

        let unit_file = parts[0];
        let state = parts[1].to_string();
        let vendor_preset = parts.get(2).unwrap_or(&"").to_string();

        // Extract unit type from the filename
        let unit_type = if unit_file.ends_with(".service") {
            "service"
        } else if unit_file.ends_with(".timer") {
            "timer"
        } else if unit_file.ends_with(".socket") {
            "socket"
        } else {
            "other"
        };

        // Skip non-service types for the startup manager
        let name = unit_file.to_string();

        units.push(SystemdUnit {
            name,
            unit_type: unit_type.to_string(),
            state,
            scope: scope.to_string(),
            vendor_preset,
        });
    }
}

/// Vendor-specific flags that can override the standard `Hidden` key.
const AUTOSTART_VENDOR_KEYS: [&str; 2] = ["X-GNOME-Autostart-enabled", "X-KDE-Autostart-enabled"];

/// Resolve the effective state: GNOME and KDE each honour `Hidden`, but an
/// explicit vendor flag can disagree with it, so any disabling key wins.
fn autostart_enabled(content: &str) -> bool {
    !content.lines().any(|line| {
        let Some((key, value)) = line.trim().split_once('=') else {
            return false;
        };
        let value = value.trim();
        match key.trim() {
            "Hidden" => value == "true",
            key if AUTOSTART_VENDOR_KEYS.contains(&key) => value == "false",
            _ => false,
        }
    })
}

/// Keep `Hidden` and any existing vendor flags in sync so both desktops honour
/// the same state. Unrelated lines and keys are preserved; a missing `Hidden`
/// is inserted after `[Desktop Entry]`, and absent vendor keys are not invented.
fn apply_autostart_state(content: &str, enabled: bool) -> String {
    let mut lines: Vec<String> = content.lines().map(|line| line.to_string()).collect();
    let hidden_value = if enabled { "false" } else { "true" };
    let vendor_value = if enabled { "true" } else { "false" };
    let mut found_hidden = false;

    for line in &mut lines {
        let Some((key, _)) = line.trim().split_once('=') else {
            continue;
        };
        match key.trim() {
            "Hidden" => {
                *line = format!("Hidden={hidden_value}");
                found_hidden = true;
            }
            key if AUTOSTART_VENDOR_KEYS.contains(&key) => {
                *line = format!("{key}={vendor_value}");
            }
            _ => {}
        }
    }

    if !found_hidden {
        let insert_pos = lines
            .iter()
            .position(|line| line.trim() == "[Desktop Entry]")
            .map_or(lines.len(), |pos| pos + 1);
        lines.insert(insert_pos, format!("Hidden={hidden_value}"));
    }

    lines.join("\n")
}

/// List XDG autostart entries from ~/.config/autostart/
#[tauri::command]
pub async fn list_autostart_entries() -> Result<Vec<AutostartEntry>, String> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    let autostart_dir = home.join(".config/autostart");

    if !autostart_dir.exists() {
        return Ok(vec![]);
    }

    let mut entries = Vec::new();

    let dir_entries =
        fs::read_dir(&autostart_dir).map_err(|e| format!("Failed to read autostart dir: {e}"))?;

    for entry in dir_entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }

        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let mut name = String::new();
        let mut exec = String::new();
        let mut comment = String::new();
        let enabled = autostart_enabled(&content);
        let mut icon: Option<String> = None;

        for line in content.lines() {
            let trimmed = line.trim();
            if let Some((key, val)) = trimmed.split_once('=') {
                match key.trim() {
                    "Name" => name = val.trim().to_string(),
                    "Exec" => exec = val.trim().to_string(),
                    "Comment" => comment = val.trim().to_string(),
                    "Icon" => icon = Some(val.trim().to_string()),
                    _ => {}
                }
            }
        }

        if name.is_empty() {
            name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown")
                .to_string();
        }

        entries.push(AutostartEntry {
            name,
            exec,
            comment,
            enabled,
            file_path: path.to_string_lossy().to_string(),
            icon,
        });
    }

    Ok(entries)
}

/// Enable or disable a systemd service unit
#[tauri::command]
pub async fn toggle_service_unit(name: String, enabled: bool, scope: String) -> Result<(), String> {
    if !binary_exists("systemctl").await {
        return Err("systemctl is not available".to_string());
    }

    let action = if enabled { "enable" } else { "disable" };

    let mut args = vec!["systemctl"];
    if scope == "user" {
        // User services don't need pkexec
        let output = Command::new("systemctl")
            .args(["--user", action, &name])
            .output()
            .await
            .map_err(|e| format!("Failed to run systemctl: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).to_string();
            log_to_file(
                "ERROR",
                &format!("toggle_service_unit {name} failed: {err}"),
            );
            return Err(format!("systemctl {action} failed: {err}"));
        }
    } else {
        // System services need elevation
        args.extend(&[action, &name]);
        let output = Command::new("pkexec")
            .args(&args)
            .output()
            .await
            .map_err(|e| format!("Failed to run pkexec: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).to_string();
            log_to_file(
                "ERROR",
                &format!("toggle_service_unit {name} failed: {err}"),
            );
            return Err(format!("systemctl {action} failed: {err}"));
        }
    }

    log_to_file("INFO", &format!("Service {name} {action}d (scope={scope})"));
    Ok(())
}

/// Toggle an XDG autostart entry, keeping GNOME and KDE flags in sync
#[tauri::command]
pub async fn toggle_autostart(file_path: String, enabled: bool) -> Result<(), String> {
    let autostart_dir = get_autostart_dir()?;
    let canonical_path = validate_autostart_file_path(&file_path, &autostart_dir)?;
    let content = fs::read_to_string(&canonical_path)
        .map_err(|e| format!("Failed to read desktop file: {e}"))?;
    let new_content = apply_autostart_state(&content, enabled);

    fs::write(&canonical_path, new_content)
        .map_err(|e| format!("Failed to write desktop file: {e}"))?;

    log_to_file(
        "INFO",
        &format!(
            "Autostart entry {} enabled={enabled}",
            canonical_path.display()
        ),
    );
    Ok(())
}

fn get_autostart_dir() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "Could not determine user home directory".to_string())?;
    let autostart_dir = home.join(".config/autostart");
    if !autostart_dir.exists() {
        fs::create_dir_all(&autostart_dir)
            .map_err(|e| format!("Failed to create autostart directory: {e}"))?;
    }
    autostart_dir
        .canonicalize()
        .map_err(|e| format!("Failed to canonicalize autostart directory: {e}"))
}

fn validate_autostart_file_path(file_path: &str, autostart_dir: &Path) -> Result<PathBuf, String> {
    let path = PathBuf::from(file_path);
    if !path.exists() {
        return Err("File does not exist".to_string());
    }
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("Invalid path: {e}"))?;
    if !canonical.starts_with(autostart_dir) {
        return Err("Security violation: path is outside ~/.config/autostart".to_string());
    }
    if canonical.extension().and_then(|e| e.to_str()) != Some("desktop") {
        return Err("Invalid file: must be a .desktop file".to_string());
    }
    Ok(canonical)
}

/// Create or update an XDG autostart entry
#[tauri::command]
pub async fn save_autostart_entry(
    original_file_path: Option<String>,
    name: String,
    exec: String,
    comment: String,
    enabled: bool,
) -> Result<AutostartEntry, String> {
    if name.contains('\n')
        || name.contains('\r')
        || exec.contains('\n')
        || exec.contains('\r')
        || comment.contains('\n')
        || comment.contains('\r')
    {
        return Err("Fields must not contain newline characters".to_string());
    }

    let trimmed_name = name.trim();
    let trimmed_exec = exec.trim();
    let trimmed_comment = comment.trim();

    if trimmed_name.is_empty() {
        return Err("Application name is required".to_string());
    }
    if trimmed_exec.is_empty() {
        return Err("Command / executable is required".to_string());
    }

    let autostart_dir = get_autostart_dir()?;

    if let Some(orig_path) = original_file_path.filter(|p| !p.trim().is_empty()) {
        let canonical_path = validate_autostart_file_path(&orig_path, &autostart_dir)?;
        let content = fs::read_to_string(&canonical_path)
            .map_err(|e| format!("Failed to read desktop file: {e}"))?;

        let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
        let mut found_name = false;
        let mut found_exec = false;
        let mut found_comment = false;
        let mut icon: Option<String> = None;

        for line in &mut lines {
            let trimmed = line.trim().to_string();
            if trimmed.starts_with("Name=") {
                *line = format!("Name={trimmed_name}");
                found_name = true;
            } else if trimmed.starts_with("Exec=") {
                *line = format!("Exec={trimmed_exec}");
                found_exec = true;
            } else if trimmed.starts_with("Comment=") {
                *line = format!("Comment={trimmed_comment}");
                found_comment = true;
            } else if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim() == "Icon" {
                    icon = Some(v.trim().to_string());
                }
            }
        }

        let mut insert_pos = 0;
        for (i, line) in lines.iter().enumerate() {
            if line.trim() == "[Desktop Entry]" {
                insert_pos = i + 1;
                break;
            }
        }
        if insert_pos == 0 && lines.is_empty() {
            lines.push("[Desktop Entry]".to_string());
            lines.push("Type=Application".to_string());
            insert_pos = lines.len();
        }

        if !found_name {
            lines.insert(insert_pos, format!("Name={trimmed_name}"));
            insert_pos += 1;
        }
        if !found_exec {
            lines.insert(insert_pos, format!("Exec={trimmed_exec}"));
            insert_pos += 1;
        }
        if !found_comment && !trimmed_comment.is_empty() {
            lines.insert(insert_pos, format!("Comment={trimmed_comment}"));
        }

        let new_content = apply_autostart_state(&lines.join("\n"), enabled);
        fs::write(&canonical_path, new_content)
            .map_err(|e| format!("Failed to update desktop file: {e}"))?;

        log_to_file(
            "INFO",
            &format!("Updated autostart entry: {}", canonical_path.display()),
        );

        Ok(AutostartEntry {
            name: trimmed_name.to_string(),
            exec: trimmed_exec.to_string(),
            comment: trimmed_comment.to_string(),
            enabled,
            file_path: canonical_path.to_string_lossy().to_string(),
            icon,
        })
    } else {
        let mut safe_stem: String = trimmed_name
            .to_lowercase()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        while safe_stem.contains("__") {
            safe_stem = safe_stem.replace("__", "_");
        }
        safe_stem = safe_stem.trim_matches('_').to_string();
        if safe_stem.is_empty() {
            safe_stem = "autostart-app".to_string();
        }

        let mut target_path = autostart_dir.join(format!("{safe_stem}.desktop"));
        if target_path.exists() {
            let timestamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            target_path = autostart_dir.join(format!("{safe_stem}-{timestamp}.desktop"));
        }

        // Values are filled by apply_autostart_state so every desktop sees the same state.
        let template = format!(
            "[Desktop Entry]\n\
            Type=Application\n\
            Name={trimmed_name}\n\
            Exec={trimmed_exec}\n\
            Comment={trimmed_comment}\n\
            Hidden=\n\
            NoDisplay=false\n\
            X-GNOME-Autostart-enabled=\n\
            X-KDE-Autostart-enabled=\n"
        );
        let content = format!("{}\n", apply_autostart_state(&template, enabled));

        fs::write(&target_path, content)
            .map_err(|e| format!("Failed to create desktop file: {e}"))?;

        log_to_file(
            "INFO",
            &format!("Created autostart entry: {}", target_path.display()),
        );

        Ok(AutostartEntry {
            name: trimmed_name.to_string(),
            exec: trimmed_exec.to_string(),
            comment: trimmed_comment.to_string(),
            enabled,
            file_path: target_path.to_string_lossy().to_string(),
            icon: None,
        })
    }
}

/// Delete an XDG autostart entry file
#[tauri::command]
pub async fn delete_autostart_entry(file_path: String) -> Result<(), String> {
    let autostart_dir = get_autostart_dir()?;
    let canonical_path = validate_autostart_file_path(&file_path, &autostart_dir)?;
    fs::remove_file(&canonical_path)
        .map_err(|e| format!("Failed to delete desktop file: {e}"))?;
    log_to_file(
        "INFO",
        &format!("Deleted autostart entry: {}", canonical_path.display()),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabling_clears_stale_hidden_and_vendor_flags() {
        let original = "[Desktop Entry]\n\
            Type=Application\n\
            Exec=app\n\
            Hidden=true\n\
            X-GNOME-Autostart-enabled=false\n\
            X-KDE-Autostart-enabled=false\n";
        let updated = apply_autostart_state(original, true);

        assert_eq!(
            updated,
            "[Desktop Entry]\n\
             Type=Application\n\
             Exec=app\n\
             Hidden=false\n\
             X-GNOME-Autostart-enabled=true\n\
             X-KDE-Autostart-enabled=true"
        );
        assert!(autostart_enabled(&updated));
    }

    #[test]
    fn disabling_sets_hidden_and_vendor_flags_false() {
        let original = "[Desktop Entry]\n\
            Name=App\n\
            Hidden=false\n\
            X-GNOME-Autostart-enabled=true\n\
            X-KDE-Autostart-enabled=true\n\
            Other=keep\n";
        let updated = apply_autostart_state(original, false);

        assert_eq!(
            updated,
            "[Desktop Entry]\n\
             Name=App\n\
             Hidden=true\n\
             X-GNOME-Autostart-enabled=false\n\
             X-KDE-Autostart-enabled=false\n\
             Other=keep"
        );
        assert!(!autostart_enabled(&updated));
    }

    #[test]
    fn vendor_only_entries_report_the_effective_state() {
        assert!(!autostart_enabled(
            "[Desktop Entry]\nX-KDE-Autostart-enabled=false\n"
        ));
        assert!(autostart_enabled(
            "[Desktop Entry]\nX-GNOME-Autostart-enabled=true\n"
        ));
        assert!(!autostart_enabled(
            "[Desktop Entry]\nHidden=false\nX-KDE-Autostart-enabled=false\n"
        ));
        assert!(autostart_enabled("[Desktop Entry]\nHidden=false\n"));

        let kde_only =
            apply_autostart_state("[Desktop Entry]\nX-KDE-Autostart-enabled=false\n", false);
        assert_eq!(
            kde_only,
            "[Desktop Entry]\nHidden=true\nX-KDE-Autostart-enabled=false"
        );
    }

    #[test]
    fn unknown_keys_and_unrelated_lines_survive() {
        let original = "# header\n\
            \n\
            [Desktop Entry]\n\
            Type=Application\n\
            Exec=/usr/bin/app --flag=x=y\n\
            Icon=app\n\
            Hidden=true\n\
            X-Custom=keep\n\
            #X-GNOME-Autostart-enabled=false\n\
            \n\
            [Desktop Action extra]\n\
            Name=Extra\n\
            Exec=extra\n";
        let updated = apply_autostart_state(original, true);

        assert_eq!(
            updated,
            original.replace("Hidden=true", "Hidden=false").trim_end()
        );
        assert!(updated.contains("#X-GNOME-Autostart-enabled=false"));
        assert!(updated.contains("[Desktop Action extra]\nName=Extra"));
    }

    #[test]
    fn no_duplicate_keys_are_introduced() {
        let once = apply_autostart_state(
            "[Desktop Entry]\n\
             Hidden=true\n\
             X-GNOME-Autostart-enabled=false\n\
             X-KDE-Autostart-enabled=false\n",
            true,
        );
        assert_eq!(apply_autostart_state(&once, true), once);

        for key in [
            "Hidden",
            "X-GNOME-Autostart-enabled",
            "X-KDE-Autostart-enabled",
        ] {
            assert_eq!(
                once.lines()
                    .filter(|line| line.trim_start().starts_with(&format!("{key}=")))
                    .count(),
                1,
                "duplicate {key}"
            );
        }

        // Vendor keys that were not in the file are not invented.
        assert_eq!(
            apply_autostart_state("[Desktop Entry]\nName=App\n", true),
            "[Desktop Entry]\nHidden=false\nName=App"
        );
    }

    #[test]
    fn autostart_paths_outside_the_autostart_dir_are_rejected() {
        let outside = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let err = validate_autostart_file_path(
            outside.to_str().expect("manifest path is UTF-8"),
            Path::new("/nonexistent/autostart"),
        )
        .expect_err("path outside the autostart dir must be refused");
        assert!(err.contains("outside ~/.config/autostart"));
    }
}
