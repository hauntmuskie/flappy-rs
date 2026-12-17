use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveData {
    pub best: u32,
    pub muted: bool,
}

pub fn load() -> SaveData {
    let Some(path) = save_path() else {
        return SaveData::default();
    };
    let Ok(contents) = fs::read_to_string(path) else {
        return SaveData::default();
    };
    decode(&contents)
}

pub fn save(data: SaveData) {
    let Some(path) = save_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, encode(data));
}

fn encode(data: SaveData) -> String {
    format!(
        "flappy-save-v1\nbest={}\nmuted={}\n",
        data.best,
        if data.muted { 1 } else { 0 }
    )
}

fn decode(contents: &str) -> SaveData {
    let mut data = SaveData::default();
    for line in contents.lines() {
        if let Some(value) = line.strip_prefix("best=") {
            data.best = value.trim().parse().unwrap_or(0);
        } else if let Some(value) = line.strip_prefix("muted=") {
            data.muted = value.trim() == "1";
        }
    }
    data
}

fn save_path() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("FLAPPY_SAVE_DIR") {
        return Some(PathBuf::from(dir).join("save.txt"));
    }
    data_dir().map(|dir| dir.join("save.txt"))
}

fn data_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("FlappyBird"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|dir| {
            PathBuf::from(dir)
                .join("Library")
                .join("Application Support")
                .join("FlappyBird")
        })
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|dir| PathBuf::from(dir).join(".local/share")))
            .map(|dir| dir.join("flappy-bird"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_save_data() {
        let data = SaveData {
            best: 27,
            muted: true,
        };
        assert_eq!(decode(&encode(data)), data);
    }

    #[test]
    fn malformed_values_fall_back_to_defaults() {
        let data = decode("best=oops\nmuted=maybe\n");
        assert_eq!(data.best, 0);
        assert!(!data.muted);
    }
}
