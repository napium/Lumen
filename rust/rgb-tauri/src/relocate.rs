//! Umzug von der Installation pro Benutzer (`%LOCALAPPDATA%\Lumen`, für jedes Programm beschreibbar)
//! nach `C:\Program Files\Lumen`. Lumen läuft mit Adminrechten und darf deshalb nicht aus einem
//! beschreibbaren Ordner starten.

use rgb_core::config::installed_data_dir;
use std::path::{Path, PathBuf};

/// Die Profildatei zuletzt: Erst wenn sie da ist, gilt der Umzug der Daten als erledigt.
const DATA_FILES: [&str; 6] = ["rgb_config.json", "rgb_profiles.json.bak", "hardware.json", "lumen_fans.json", "Lumen.log", "rgb_profiles.json"];

/// Vor allem anderen aufzurufen, damit Log und Profile schon am neuen Ort liegen.
pub fn run() {
    let Some(data) = installed_data_dir() else { return };
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
    // Kein beschreibbares Arbeitsverzeichnis, aus dem sich DLLs unterschieben lassen
    if let Some(dir) = exe.parent() {
        let _ = std::env::set_current_dir(dir);
    }
    let old = PathBuf::from(local).join("Lumen");
    if let Err(e) = copy_data(&old, &data) {
        eprintln!("[-] Einstellungen konnten nicht übernommen werden: {e}");
    }
    if old.join("Lumen.exe").is_file() {
        std::thread::spawn(move || {
            if let Err(e) = crate::run_ps(&cleanup_script(&old, &exe)) {
                crate::logger::warn(&format!("Alte Installation nicht vollständig entfernt: {e}"));
            } else {
                crate::logger::info("Alte Installation in AppData entfernt, Autostart zeigt auf Program Files");
            }
        });
    }
}

/// Kopiert die Einstellungen einmalig; die alten Dateien bleiben als Sicherung liegen.
fn copy_data(old: &Path, new: &Path) -> std::io::Result<()> {
    if new.join("rgb_profiles.json").exists() || !old.join("rgb_profiles.json").is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(new.join("plugins"))?;
    if let Ok(plugins) = std::fs::read_dir(old.join("plugins")) {
        for entry in plugins.flatten().filter(|e| e.path().is_file()) {
            std::fs::copy(entry.path(), new.join("plugins").join(entry.file_name()))?;
        }
    }
    for name in DATA_FILES {
        if old.join(name).is_file() {
            std::fs::copy(old.join(name), new.join(name))?;
        }
    }
    Ok(())
}

/// Stellt Autostart und Verknüpfungen um und entfernt dann die alte EXE. Scheitert ein Schritt, bleibt
/// sie liegen, damit nichts ins Leere zeigt; beim nächsten Start wird es erneut versucht.
fn cleanup_script(old: &Path, exe: &Path) -> String {
    let quote = |p: &Path| p.display().to_string().replace('\'', "''");
    let (old_exe, old_uninstall) = (quote(&old.join("Lumen.exe")), quote(&old.join("uninstall.exe")));
    let (new_exe, new_dir) = (quote(exe), quote(exe.parent().unwrap_or(exe)));
    format!(
        "$ErrorActionPreference = 'Stop'; $old = '{old_exe}'; $new = '{new_exe}'; \
         $t = Get-ScheduledTask -TaskName '{task}' -ErrorAction SilentlyContinue; \
         if ($t -and $t.Actions[0].Execute.Trim([char]34) -eq $old) {{ \
           $a = New-ScheduledTaskAction -Execute $new -Argument '--minimized' -WorkingDirectory '{new_dir}'; \
           Set-ScheduledTask -TaskName '{task}' -Action $a | Out-Null \
         }}; \
         $ws = New-Object -ComObject WScript.Shell; \
         foreach ($pair in @(@('Programs', 'CommonPrograms'), @('DesktopDirectory', 'CommonDesktopDirectory'))) {{ \
           $link = Join-Path ([Environment]::GetFolderPath($pair[0])) 'Lumen.lnk'; \
           if (Test-Path $link) {{ \
             $s = $ws.CreateShortcut($link); \
             if ($s.TargetPath -eq $old) {{ \
               if (Test-Path (Join-Path ([Environment]::GetFolderPath($pair[1])) 'Lumen.lnk')) {{ Remove-Item $link }} \
               else {{ $s.TargetPath = $new; $s.WorkingDirectory = '{new_dir}'; $s.IconLocation = $new + ',0'; $s.Save() }} \
             }} \
           }} \
         }}; \
         Remove-Item 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Lumen' -Recurse -ErrorAction SilentlyContinue; \
         Remove-Item $old -Force; \
         Remove-Item '{old_uninstall}' -Force -ErrorAction SilentlyContinue",
        task = crate::TASK_NAME,
    )
}

#[cfg(test)]
mod tests {
    use super::copy_data;

    #[test]
    fn settings_move_once_and_originals_stay() {
        let root = std::env::temp_dir().join(format!("lumen-relocate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (old, new) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(old.join("plugins")).unwrap();
        std::fs::write(old.join("rgb_profiles.json"), "alt").unwrap();
        std::fs::write(old.join("plugins").join("a.wasm"), "p").unwrap();
        std::fs::write(old.join("Lumen.exe"), "x").unwrap();

        copy_data(&old, &new).unwrap();
        assert_eq!(std::fs::read_to_string(new.join("rgb_profiles.json")).unwrap(), "alt");
        assert!(new.join("plugins").join("a.wasm").is_file());
        assert!(!new.join("Lumen.exe").exists());
        assert!(old.join("rgb_profiles.json").is_file());

        // Neuere Einstellungen werden nicht wieder überschrieben
        std::fs::write(new.join("rgb_profiles.json"), "neu").unwrap();
        copy_data(&old, &new).unwrap();
        assert_eq!(std::fs::read_to_string(new.join("rgb_profiles.json")).unwrap(), "neu");
        let _ = std::fs::remove_dir_all(&root);
    }
}
