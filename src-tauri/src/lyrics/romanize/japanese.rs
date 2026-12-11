use std::borrow::Cow;
use std::sync::OnceLock;

use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use wana_kana::ConvertJapanese;

use super::{is_cjk, is_cjk_or_ascii_punctuation, is_kana, map_punctuation, needs_space_before};

static JP_SEGMENTER: OnceLock<Option<Segmenter>> = OnceLock::new();

fn jp_segmenter() -> Option<&'static Segmenter> {
    JP_SEGMENTER
        .get_or_init(|| {
            load_dictionary("embedded://ipadic")
                .ok()
                .map(|dict| Segmenter::new(Mode::Normal, dict, None))
        })
        .as_ref()
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PrevJpToken {
    is_prefix: bool,
    is_sahen_noun: bool,
    ends_with_sokuon: bool,
}

fn should_attach_jp_token(
    prev: Option<PrevJpToken>,
    pos1: &str,
    pos2: &str,
    base: &str,
    surface: &str,
    kana: &str,
) -> bool {
    let Some(prev) = prev else {
        return false;
    };

    // Always glue across a trailing small tsu (っ/ッ) so gemination works (e.g. 言っ+て -> itte, だっ+た -> datta).
    if prev.ends_with_sokuon {
        return true;
    }
    // Prefixes attach directly to the following word (e.g. お+願い -> onegai).
    if prev.is_prefix {
        return true;
    }
    // Suru-verb stem attached to sahen noun (e.g. 愛+さ+れ+たい -> aisaretai).
    if prev.is_sahen_noun
        && pos1 == "動詞"
        && matches!(surface, "する" | "し" | "さ" | "せ" | "すれ" | "しろ" | "せよ")
    {
        return true;
    }
    // Copulas (だ / です) stand cleanly as their own word after nouns (e.g. 真実+だった -> shinjitsu datta).
    if pos1 == "助動詞" {
        return !matches!(base, "だ" | "です");
    }
    // Suffixes & dependent verbs attach to stems (e.g. 現象+界 -> genshoukai, 見+て+る -> miteru).
    if pos2 == "接尾" || (pos1 == "動詞" && pos2 == "非自立") {
        return true;
    }
    // Conjunctive particles て/で/ば/ながら attach naturally to verbs (見てる, しないで).
    if pos1 == "助詞"
        && pos2 == "接続助詞"
        && matches!(surface, "て" | "で" | "ば" | "ても" | "でも" | "つつ" | "ながら")
    {
        return true;
    }
    // Small kana or prolonged sound mark always attaches to the preceding kana.
    if kana.starts_with('ー')
        || kana.starts_with('ッ')
        || kana.starts_with('っ')
        || matches!(
            kana.chars().next(),
            Some(
                'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ' | 'ャ' | 'ュ' | 'ョ'
                | 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'ゃ' | 'ゅ' | 'ょ'
            )
        )
    {
        return true;
    }

    false
}

/// Expands Katakana chōonpu (`ー`) into the corresponding long vowel before calling `to_romaji`,
/// producing natural song-lyric Hepburn romaji (e.g., `ストーリー` -> `sutoorii`, `カー` -> `kaa`)
/// instead of hyphenated `"suto-ri-"`.
fn expand_choonpu(kana: &str) -> String {
    let mut out = String::with_capacity(kana.len() + 8);
    let mut last_vowel: Option<char> = None;

    for ch in kana.chars() {
        if ch == 'ー' {
            if let Some(v) = last_vowel {
                out.push(v);
            }
            continue;
        }
        out.push(ch);
        if let Some(v) = kana_vowel_char(ch) {
            last_vowel = Some(v);
        } else if !matches!(ch, 'ッ' | 'っ' | 'ン' | 'ん') {
            last_vowel = None;
        }
    }
    out
}

fn kana_vowel_char(ch: char) -> Option<char> {
    // Normalize Hiragana to Katakana for a single vowel lookup table.
    let kata = if ('\u{3041}'..='\u{3096}').contains(&ch) {
        char::from_u32(ch as u32 + 0x60).unwrap_or(ch)
    } else {
        ch
    };

    match kata {
        'ア' | 'ァ' | 'カ' | 'ガ' | 'サ' | 'ザ' | 'タ' | 'ダ' | 'ナ' | 'ハ' | 'バ' | 'パ'
        | 'マ' | 'ヤ' | 'ャ' | 'ラ' | 'ワ' | 'ヮ' => Some('ア'),
        'イ' | 'ィ' | 'キ' | 'ギ' | 'シ' | 'ジ' | 'チ' | 'ヂ' | 'ニ' | 'ヒ' | 'ビ' | 'ピ'
        | 'ミ' | 'リ' | 'ヰ' => Some('イ'),
        'ウ' | 'ゥ' | 'ヴ' | 'ク' | 'グ' | 'ス' | 'ズ' | 'ツ' | 'ヅ' | 'ヌ' | 'フ' | 'ブ'
        | 'プ' | 'ム' | 'ユ' | 'ュ' | 'ル' => Some('ウ'),
        'エ' | 'ェ' | 'ケ' | 'ゲ' | 'セ' | 'ゼ' | 'テ' | 'デ' | 'ネ' | 'ヘ' | 'ベ' | 'ペ'
        | 'メ' | 'レ' | 'ヱ' => Some('エ'),
        'オ' | 'ォ' | 'コ' | 'ゴ' | 'ソ' | 'ゾ' | 'ト' | 'ド' | 'ノ' | 'ホ' | 'ボ' | 'ポ'
        | 'モ' | 'ヨ' | 'ョ' | 'ロ' | 'ヲ' => Some('オ'),
        _ => None,
    }
}

fn flush_kana_chunk(out: &mut String, kana_buf: &mut String) {
    if kana_buf.is_empty() {
        return;
    }
    let expanded = expand_choonpu(kana_buf);
    let romaji = expanded.to_romaji();
    if !romaji.is_empty() {
        if needs_space_before(out) {
            out.push(' ');
        }
        out.push_str(&romaji);
    }
    kana_buf.clear();
}

pub(super) fn romanize_japanese(input: &str) -> String {
    let Some(segmenter) = jp_segmenter() else {
        return expand_choonpu(input).to_romaji();
    };

    let Ok(mut tokens) = segmenter.segment(Cow::Borrowed(input)) else {
        return expand_choonpu(input).to_romaji();
    };

    let mut out = String::with_capacity(input.len() * 2);
    let mut kana_buf = String::new();
    let mut prev_jp: Option<PrevJpToken> = None;

    for token in tokens.iter_mut() {
        // Borrow directly from `input` when Cow::Borrowed (zero per-token String allocation).
        let (borrowed_surface, owned_surface) = match &token.surface {
            Cow::Borrowed(s) => (Some(*s), None),
            Cow::Owned(s) => (None, Some(s.clone())),
        };
        let surface: &str = borrowed_surface
            .or(owned_surface.as_deref())
            .unwrap_or("");

        if surface.trim().is_empty() {
            flush_kana_chunk(&mut out, &mut kana_buf);
            prev_jp = None;
            continue;
        }

        // Borrow IPADIC feature fields directly without cloning a Vec<String> per token.
        let details = token.details();
        let pos1 = details.first().copied().unwrap_or("");
        let pos2 = details.get(1).copied().unwrap_or("");
        let base = details.get(6).copied().unwrap_or("");
        let reading = details
            .get(7)
            .copied()
            .filter(|r| !r.is_empty() && *r != "*");

        // Punctuation & symbols
        if pos1 == "記号" || surface.chars().all(is_cjk_or_ascii_punctuation) {
            flush_kana_chunk(&mut out, &mut kana_buf);
            prev_jp = None;
            for ch in surface.chars() {
                if let Some(mapped) = map_punctuation(ch) {
                    out.push_str(mapped);
                } else if ch.is_ascii_punctuation() {
                    out.push(ch);
                }
            }
            continue;
        }

        // Preserve embedded English / Latin words inside Japanese lyrics untouched.
        let has_jp_chars = surface
            .chars()
            .any(|c| is_kana(c) || is_cjk(c) || c == '々' || c == 'ー');
        if !has_jp_chars {
            flush_kana_chunk(&mut out, &mut kana_buf);
            prev_jp = None;
            if needs_space_before(&out) {
                out.push(' ');
            }
            out.push_str(surface);
            continue;
        }

        // Grammatical particles whose spoken reading differs from literal kana spelling.
        if pos1 == "助詞" && matches!(surface, "は" | "へ" | "を") {
            flush_kana_chunk(&mut out, &mut kana_buf);
            prev_jp = None;
            let particle = match surface {
                "は" => "wa",
                "へ" => "e",
                _ => "o",
            };
            if needs_space_before(&out) {
                out.push(' ');
            }
            out.push_str(particle);
            continue;
        }

        // Use dictionary Katakana reading when available, otherwise surface kana.
        let kana = reading.unwrap_or(surface);

        if !should_attach_jp_token(prev_jp, pos1, pos2, base, surface, kana) {
            flush_kana_chunk(&mut out, &mut kana_buf);
        }

        kana_buf.push_str(kana);
        prev_jp = Some(PrevJpToken {
            is_prefix: pos1 == "接頭詞",
            is_sahen_noun: pos1 == "名詞" && pos2 == "サ変接続",
            ends_with_sokuon: kana.ends_with('ッ') || kana.ends_with('っ'),
        });
    }

    flush_kana_chunk(&mut out, &mut kana_buf);
    out
}
