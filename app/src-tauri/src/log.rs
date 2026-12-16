//! アプリの記録(titanokorys.log。アプリのデータの中)。Windows のリリース版はコンソールが無いので、
//! 起動の失敗と画面の JS の失敗はここに書く。stderr にも出す(開発中に見えるように)。
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// ログのファイル名(アプリのデータの中)。
pub const LOG_FILE: &str = "titanokorys.log";
/// 1 行の長さの上限(文字数)。画面の JS が大量の失敗を送っても、ログが膨らみすぎないように切る。
const MAX_CHARS: usize = 2000;

/// ログのファイルの場所。
pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(LOG_FILE)
}

/// 1 行を足す(時刻の秒と、改行を除いた文)。stderr にも出す(失敗・開発中の確認のため)。
pub fn append(data_dir: &Path, text: &str) {
    eprintln!("{}", one_line(text));
    record(data_dir, text);
}

/// ログのファイルにだけ 1 行を足す(普段の起動で出す確認の行。stderr は静かなままにする)。書けなければ stderr に出す。
pub fn record(data_dir: &Path, text: &str) {
    let line = one_line(text);
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let written = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path(data_dir))
        .and_then(|mut f| writeln!(f, "{secs} {line}"));
    if let Err(e) = written {
        eprintln!("ログを書けませんでした: {e}");
    }
}

/// 改行を空白にし、長すぎるものを切る(1 件が 1 行に収まるように)。
fn one_line(text: &str) -> String {
    let flat: String = text.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
    if flat.chars().count() <= MAX_CHARS {
        flat
    } else {
        let head: String = flat.chars().take(MAX_CHARS).collect();
        format!("{head}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_one_line_and_long_ones_are_cut() {
        assert_eq!(one_line("a\nb\r\nc"), "a b  c");
        let long = "あ".repeat(MAX_CHARS + 5);
        let cut = one_line(&long);
        assert_eq!(cut.chars().count(), MAX_CHARS + 1, "上限の文字に … を足す");
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn lines_are_appended_to_the_log_file() {
        let dir = tempfile::tempdir().unwrap();
        append(dir.path(), "first");
        append(dir.path(), "second\nline");
        let text = std::fs::read_to_string(path(dir.path())).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].ends_with(" first"), "{text}");
        assert!(lines[1].ends_with(" second line"), "{text}");
    }
}
