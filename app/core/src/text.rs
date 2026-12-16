//! 文字の照合と時間の変換(Python 版 db.norm_key / db.to_ms と同じ動き)。

use unicode_normalization::UnicodeNormalization;

/// 照合用のキー。'Bergsøytjønn' と OCR の 'Bergsoytjonn' を同じにする(大小・記号・アクセントを無視)。
pub fn norm_key(s: &str) -> String {
    let lowered: String = s.to_lowercase().chars().map(translit).collect();
    lowered.nfkd().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// NFKD で分解できない文字の置き換え(Python 版の _TRANSLIT と同じ)。
pub fn translit(c: char) -> String {
    match c {
        'ø' => "o".into(),
        'æ' => "ae".into(),
        'œ' => "oe".into(),
        'ß' => "ss".into(),
        'ł' => "l".into(),
        'đ' => "d".into(),
        'ı' => "i".into(),
        _ => c.to_string(),
    }
}

/// '05:25.566' / '+00:21.877' / '-00:28.906' → ミリ秒。読めなければ None。
pub fn to_ms(t: &str) -> Option<i64> {
    let t = t.trim();
    let (sign, body) = match t.chars().next()? {
        '-' => (-1, &t[1..]),
        '+' => (1, &t[1..]),
        _ => (1, t),
    };
    let (m, rest) = body.split_once(':')?;
    let (s, ms) = rest.split_once('.')?;
    if m.is_empty() || m.len() > 2 || s.len() != 2 || ms.len() != 3 {
        return None;
    }
    let all_digits = |x: &str| x.chars().all(|c| c.is_ascii_digit());
    if !(all_digits(m) && all_digits(s) && all_digits(ms)) {
        return None;
    }
    let v = (m.parse::<i64>().ok()? * 60 + s.parse::<i64>().ok()?) * 1000 + ms.parse::<i64>().ok()?;
    Some(sign * v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_key_ignores_case_accents_and_symbols() {
        assert_eq!(norm_key("Bergsøytjønn"), "bergsoytjonn");
        assert_eq!(norm_key("Bergsoytjonn"), norm_key("Bergsøytjønn"));
        assert_eq!(norm_key("La Bollène-Vésubie - Col de Turini"), "labollenevesubiecoldeturini");
        assert_eq!(norm_key("Toyota GR Yaris Rally1 HYBRID '24"), "toyotagryarisrally1hybrid24");
        assert_eq!(norm_key("Kraków Łódź"), "krakowlodz");
        assert_eq!(norm_key("Straße Æ Œ ı đ"), "strasseaeoeid");
        assert_eq!(norm_key(""), "");
    }

    #[test]
    fn to_ms_reads_times() {
        assert_eq!(to_ms("05:25.566"), Some(325_566));
        assert_eq!(to_ms("+00:21.877"), Some(21_877));
        assert_eq!(to_ms("-00:28.906"), Some(-28_906));
        assert_eq!(to_ms(" 1:02.003 "), Some(62_003));
        assert_eq!(to_ms("DNF"), None);
        assert_eq!(to_ms(""), None);
    }
}
