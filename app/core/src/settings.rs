//! settings.json(アプリのデータの場所)。前回取り込みに成功したフォルダ・自動検知のトグル・言語を覚える。

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Ja,
    En,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 前回取り込みに成功したフォルダ
    pub last_import_dir: Option<String>,
    /// 自動で新しい画像を探すか(前回の状態を保つ。初めての起動ではオン)
    pub auto_detect: bool,
    /// 選んだ言語。None なら OS の言語に合わせる
    pub lang: Option<Lang>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { last_import_dir: None, auto_detect: true, lang: None }
    }
}

impl Settings {
    /// 読めないとき(無い・壊れている)は既定値。設定が壊れてもアプリは起動できるようにする。
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(&dir.path().join("settings.json"));
        assert_eq!(s.last_import_dir, None);
        assert!(s.auto_detect);
        assert_eq!(s.lang, None);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        let s = Settings { last_import_dir: Some("/media/usb/PS5".into()), auto_detect: false, lang: Some(Lang::En) };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
    }

    #[test]
    fn broken_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"auto_detect": false, "future_option": 1}"#).unwrap();
        let s = Settings::load(&path);
        assert!(!s.auto_detect);
        assert_eq!(s.last_import_dir, None);
    }
}
