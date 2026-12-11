mod japanese;
mod korean;

use pinyin::ToPinyin;

use self::{japanese::romanize_japanese, korean::romanize_korean};
use super::parser::LyricLine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongScript {
    Latin,
    Japanese,
    Korean,
    Chinese,
    Cyrillic,
}

pub(super) fn is_kana(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}')
}

pub(super) fn is_hangul_syllable(c: char) -> bool {
    matches!(c, '\u{AC00}'..='\u{D7A3}')
}

fn is_hangul(c: char) -> bool {
    matches!(c, '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}')
}

pub(super) fn is_cjk(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}')
}

fn is_cyrillic(c: char) -> bool {
    matches!(c, '\u{0400}'..='\u{04FF}')
}

/// Detects the dominant non-Latin script across all lines of a track so pure-Kanji
/// lines inside Japanese songs are not misclassified as Chinese.
pub fn detect_song_script(lines: &[LyricLine]) -> SongScript {
    let mut has_kana = false;
    let mut has_hangul = false;
    let mut has_cjk = false;
    let mut has_cyrillic = false;

    for line in lines {
        for c in line.text.chars() {
            if is_kana(c) {
                has_kana = true;
            } else if is_hangul(c) {
                has_hangul = true;
            } else if is_cjk(c) {
                has_cjk = true;
            } else if is_cyrillic(c) {
                has_cyrillic = true;
            }
        }
    }

    if has_kana {
        SongScript::Japanese
    } else if has_hangul {
        SongScript::Korean
    } else if has_cjk {
        SongScript::Chinese
    } else if has_cyrillic {
        SongScript::Cyrillic
    } else {
        SongScript::Latin
    }
}

/// Populates `line.romanized` across all synced lines in-place when non-Latin text is present.
pub fn romanize_lines(lines: &mut [LyricLine]) {
    let song_script = detect_song_script(lines);
    if song_script == SongScript::Latin {
        for line in lines.iter_mut() {
            line.romanized = None;
        }
        return;
    }

    for line in lines.iter_mut() {
        line.romanized = romanize_text(&line.text, song_script);
    }
}

/// Romanizes a single line using the detected song script context.
/// Returns `None` if the line is already Latin/ASCII or empty.
pub fn romanize_text(text: &str, song_hint: SongScript) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut has_kana = false;
    let mut has_hangul = false;
    let mut has_cjk = false;
    let mut has_cyrillic = false;

    for c in trimmed.chars() {
        if is_kana(c) {
            has_kana = true;
        } else if is_hangul(c) {
            has_hangul = true;
        } else if is_cjk(c) {
            has_cjk = true;
        } else if is_cyrillic(c) {
            has_cyrillic = true;
        }
    }

    if !has_kana && !has_hangul && !has_cjk && !has_cyrillic {
        return None;
    }

    let script = if has_kana {
        SongScript::Japanese
    } else if has_hangul {
        SongScript::Korean
    } else if has_cjk {
        if song_hint == SongScript::Japanese {
            SongScript::Japanese
        } else {
            SongScript::Chinese
        }
    } else {
        SongScript::Cyrillic
    };

    let result = match script {
        SongScript::Japanese => romanize_japanese(trimmed),
        SongScript::Korean => romanize_korean(trimmed),
        SongScript::Chinese => romanize_chinese(trimmed),
        SongScript::Cyrillic => romanize_cyrillic(trimmed),
        SongScript::Latin => return None,
    };

    let cleaned = tidy_punctuation_spaces(&result);
    if cleaned.is_empty() || cleaned.eq_ignore_ascii_case(trimmed) {
        None
    } else {
        Some(cleaned)
    }
}

fn romanize_chinese(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        if let Some(py) = ch.to_pinyin() {
            if needs_space_before(&out) {
                out.push(' ');
            }
            out.push_str(py.plain());
        } else if let Some(mapped) = map_punctuation(ch) {
            out.push_str(mapped);
        } else {
            out.push(ch);
        }
    }
    out
}

fn romanize_cyrillic(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let mapped = match lower {
            'а' => Some("a"),
            'б' => Some("b"),
            'в' => Some("v"),
            'г' => Some("g"),
            'д' => Some("d"),
            'е' => Some("e"),
            'ё' => Some("yo"),
            'ж' => Some("zh"),
            'з' => Some("z"),
            'и' => Some("i"),
            'й' => Some("y"),
            'к' => Some("k"),
            'л' => Some("l"),
            'м' => Some("m"),
            'н' => Some("n"),
            'о' => Some("o"),
            'п' => Some("p"),
            'р' => Some("r"),
            'с' => Some("s"),
            'т' => Some("t"),
            'у' => Some("u"),
            'ф' => Some("f"),
            'х' => Some("kh"),
            'ц' => Some("ts"),
            'ч' => Some("ch"),
            'ш' => Some("sh"),
            'щ' => Some("shch"),
            'ъ' | 'ь' => Some(""),
            'ы' => Some("y"),
            'э' => Some("e"),
            'ю' => Some("yu"),
            'я' => Some("ya"),
            'і' => Some("i"),
            'ї' => Some("yi"),
            'є' => Some("ye"),
            'ґ' => Some("g"),
            _ => None,
        };

        if let Some(m) = mapped {
            if ch.is_uppercase() && !m.is_empty() {
                let mut chars = m.chars();
                if let Some(first) = chars.next() {
                    out.extend(first.to_uppercase());
                    out.push_str(chars.as_str());
                }
            } else {
                out.push_str(m);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub(super) fn is_cjk_or_ascii_punctuation(c: char) -> bool {
    c.is_ascii_punctuation() || map_punctuation(c).is_some()
}

pub(super) fn map_punctuation(c: char) -> Option<&'static str> {
    match c {
        '、' | '，' => Some(","),
        '。' => Some("."),
        '！' => Some("!"),
        '？' => Some("?"),
        '（' => Some("("),
        '）' => Some(")"),
        '「' | '『' => Some(" \""),
        '」' | '』' => Some("\""),
        '〜' | '～' => Some("~"),
        '…' => Some("..."),
        '・' | '　' => Some(" "),
        _ => None,
    }
}

pub(super) fn needs_space_before(out: &str) -> bool {
    out.chars().last().is_some_and(|c| {
        c.is_alphanumeric() || matches!(c, ',' | '.' | '!' | '?' | ')' | '"' | '~')
    })
}

fn tidy_punctuation_spaces(s: &str) -> String {
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace(" !", "!")
        .replace(" ?", "?")
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(" ~", "~")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn romanizes_japanese_lyrics_with_morphological_accuracy() {
        assert_eq!(
            romanize_text("語れない 眠れない トロイメライ", SongScript::Japanese).as_deref(),
            Some("katarenai nemurenai toroimerai")
        );
        assert_eq!(
            romanize_text("あやふや さよなら 軽い眩暈", SongScript::Japanese).as_deref(),
            Some("ayafuya sayonara karui memai")
        );
        assert_eq!(
            romanize_text("わたし愛されたい", SongScript::Japanese).as_deref(),
            Some("watashi aisaretai")
        );
        assert_eq!(
            romanize_text("あなたの見てる正体", SongScript::Japanese).as_deref(),
            Some("anata no miteru shoutai")
        );
        assert_eq!(
            romanize_text("不可思議 知りたいだけ", SongScript::Japanese).as_deref(),
            Some("fukashigi shiritai dake")
        );
        assert_eq!(
            romanize_text("夜に駆ける", SongScript::Japanese).as_deref(),
            Some("yoru ni kakeru")
        );
        assert_eq!(
            romanize_text("嘘も現実も どっちも真実だったの", SongScript::Japanese).as_deref(),
            Some("uso mo genjitsu mo dotchi mo shinjitsu datta no")
        );
        assert_eq!(
            romanize_text("本当よ 今日もひとりごと", SongScript::Japanese).as_deref(),
            Some("hontou yo kyou mo hitorigoto")
        );
        assert_eq!(
            romanize_text("なんにも無理をしないで", SongScript::Japanese).as_deref(),
            Some("nannimo muri o shinaide")
        );
        assert_eq!(
            romanize_text("誰も読めないカルテ", SongScript::Japanese).as_deref(),
            Some("dare mo yomenai karute")
        );
        assert_eq!(
            romanize_text("あなたのいない現象界", SongScript::Japanese).as_deref(),
            Some("anata no inai genshoukai")
        );
    }

    #[test]
    fn romanizes_japanese_particles_and_gemination_and_mixed_english() {
        let particle_line =
            romanize_text("わたしは君へ手を伸ばす", SongScript::Japanese).expect("romaji");
        assert!(particle_line.starts_with("watashi wa"), "got: {particle_line}");
        assert!(particle_line.contains(" e "), "got: {particle_line}");
        assert!(particle_line.contains(" o "), "got: {particle_line}");

        let gem = romanize_text("言って知った", SongScript::Japanese).expect("gemination");
        assert_eq!(gem, "itte shitta");

        let mixed = romanize_text("眠れない Dreaming ストーリー", SongScript::Japanese).expect("mixed");
        assert_eq!(mixed, "nemurenai Dreaming sutoorii");
    }

    #[test]
    fn romanizes_korean_with_phonological_rules() {
        assert_eq!(
            romanize_text("사랑해", SongScript::Korean).as_deref(),
            Some("saranghae")
        );
        assert_eq!(
            romanize_text("있어 좋아 같이 합니다 몰라 별이", SongScript::Korean).as_deref(),
            Some("isseo joa gachi hamnida molla byeori")
        );
    }

    #[test]
    fn romanizes_chinese_pinyin() {
        assert_eq!(
            romanize_text("我爱你", SongScript::Chinese).as_deref(),
            Some("wo ai ni")
        );
        assert_eq!(
            romanize_text("你好，世界！", SongScript::Chinese).as_deref(),
            Some("ni hao, shi jie!")
        );
    }

    #[test]
    fn romanizes_cyrillic_and_skips_latin() {
        let cyr = romanize_text("Привет мир", SongScript::Cyrillic).expect("cyrillic");
        assert_eq!(cyr, "Privet mir");
        assert!(romanize_text("Hello world", SongScript::Latin).is_none());
    }
}
