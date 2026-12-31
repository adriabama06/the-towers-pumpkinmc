//! Disk persistence for [`MapSnapshot`] and the arena dirty marker.

use std::path::Path;

use super::MapSnapshot;

/// File inside the plugin data folder where the pristine `game.area` snapshot is stored.
pub const SNAPSHOT_FILE_NAME: &str = "game_area.snapshot";

/// Marker file created while a match is active and removed after a clean restore.
///
/// If this file is still present when a new match starts (for example after a crash or
/// unclean shutdown), the plugin performs a full snapshot restore before starting.
pub const DIRTY_MARKER_FILE_NAME: &str = "game_area.dirty";

/// Marks the arena as dirty on disk while a match is active.
pub fn mark_arena_dirty(data_folder: &str) -> Result<(), String> {
    let path = Path::new(data_folder).join(DIRTY_MARKER_FILE_NAME);

    std::fs::write(&path, b"1")
        .map_err(|err| format!("Failed to write dirty marker '{}': {err}", path.display()))
}

/// Clears the dirty marker on disk after a clean restore or snapshot save.
pub fn clear_arena_dirty(data_folder: &str) -> Result<(), String> {
    let path = Path::new(data_folder).join(DIRTY_MARKER_FILE_NAME);

    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!(
            "Failed to remove dirty marker '{}': {err}",
            path.display()
        )),
    }
}

/// Returns whether the arena dirty marker is present on disk.
pub fn is_arena_dirty(data_folder: &str) -> bool {
    Path::new(data_folder).join(DIRTY_MARKER_FILE_NAME).exists()
}

/// Writes a snapshot to `data_folder/game_area.snapshot`, replacing any previous file.
pub fn save_snapshot_file(data_folder: &str, snapshot: &MapSnapshot) -> Result<(), String> {
    let path = Path::new(data_folder).join(SNAPSHOT_FILE_NAME);
    let temp_path = Path::new(data_folder).join(format!("{SNAPSHOT_FILE_NAME}.tmp"));
    let bytes = snapshot.encode();

    std::fs::write(&temp_path, bytes).map_err(|err| {
        format!(
            "Failed to write snapshot file '{}': {err}",
            temp_path.display()
        )
    })?;

    if let Err(err) = std::fs::rename(&temp_path, &path) {
        let _ = std::fs::remove_file(&temp_path);

        return Err(format!(
            "Failed to replace snapshot file '{}': {err}",
            path.display()
        ));
    }

    Ok(())
}

/// Loads `data_folder/game_area.snapshot`, or returns `None` when no snapshot was saved yet.
pub fn load_snapshot_file(data_folder: &str) -> Result<Option<MapSnapshot>, String> {
    let path = Path::new(data_folder).join(SNAPSHOT_FILE_NAME);

    match std::fs::read(&path) {
        Ok(bytes) => MapSnapshot::decode(&bytes)
            .map(Some)
            .map_err(|err| format!("Invalid snapshot file '{}': {err}", path.display())),

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),

        Err(err) => Err(format!(
            "Failed to read snapshot file '{}': {err}",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data_folder(label: &str) -> String {
        let data_folder = std::env::temp_dir().join(format!(
            "thetowers-{label}-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&data_folder).expect("create temp dir");
        data_folder.to_string_lossy().into_owned()
    }

    #[test]
    fn snapshot_file_saves_and_loads() {
        let data_folder = temp_data_folder("snapshot");

        assert_eq!(load_snapshot_file(&data_folder).expect("no file"), None);

        let snapshot = MapSnapshot::sample();
        save_snapshot_file(&data_folder, &snapshot).expect("save snapshot");
        assert_eq!(
            load_snapshot_file(&data_folder).expect("load snapshot"),
            Some(snapshot)
        );

        std::fs::remove_dir_all(&data_folder).expect("clean temp dir");
    }

    #[test]
    fn dirty_marker_tracks_unclean_arena_state() {
        let data_folder = temp_data_folder("dirty");

        assert!(!is_arena_dirty(&data_folder));
        clear_arena_dirty(&data_folder).expect("clearing absent marker should succeed");

        mark_arena_dirty(&data_folder).expect("mark dirty");
        assert!(is_arena_dirty(&data_folder));

        clear_arena_dirty(&data_folder).expect("clear dirty");
        assert!(!is_arena_dirty(&data_folder));

        std::fs::remove_dir_all(&data_folder).expect("clean temp dir");
    }
}
