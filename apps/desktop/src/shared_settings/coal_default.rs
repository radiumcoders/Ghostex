//! Coal (T3 Code's look) became the default look on 2026-12-12. A settings file still on the
//! untouched 2026-11-22 Default look moves to it once; every other file keeps its own colours.

use std::fs;

use super::*;
use serde_json::Value;

/// Runs `migrate_default_look_to_coal` (packages/settings-catalog/src/lib.rs, which has the why)
/// over an existing settings file from a finished setup, once. A new install, or a settings file
/// from a setup that never finished, is left on the new defaults, as `keep_old_dark_look_once`
/// (dark_look_default.rs) does. A file that cannot be read or saved writes no marker, so the next
/// start tries again.
pub fn migrate_default_look_to_coal_once() {
    let paths = ghostex_storage_paths();
    let marker = paths.default_look_coal_marker_file();
    if marker.exists() {
        return;
    }
    let settings_file = shared_sidebar_settings_path();
    let outcome = match ghostex_paths::settings_file::read(&settings_file) {
        Ok(read) => match read.object {
            Some(_)
                if super::dark_look_default::setup_in_progress(
                    &paths.state_dir,
                    &paths.gxserver_state_dir().join("state.db"),
                ) =>
            {
                "settings from an unfinished setup, Coal look"
            }
            Some(mut object) => {
                if ghostex_settings_catalog::migrate_default_look_to_coal(&mut object) {
                    let saved = serde_json::to_vec_pretty(&Value::Object(object))
                        .map_err(std::io::Error::other)
                        .and_then(|bytes| {
                            ghostex_paths::settings_file::save(&settings_file, &bytes)
                        });
                    match saved {
                        Ok(problems) => {
                            for problem in problems {
                                log::error!("Settings file: {problem}");
                            }
                            "existing settings moved to Coal or kept their own colours"
                        }
                        Err(error) => {
                            eprintln!("Ghostex could not save the Coal default look: {error}");
                            return;
                        }
                    }
                } else {
                    "existing settings already choose every look setting"
                }
            }
            None => "no settings file, Coal look",
        },
        Err(error) => {
            eprintln!("Ghostex could not read its settings to move to the Coal look: {error}");
            return;
        }
    };
    if let Some(parent) = marker.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&marker, format!("{outcome}\n"));
}
