use super::{is_hangul_syllable, map_punctuation, needs_space_before};

/// Revised Romanization of Korean with Hangul decomposition + standard phonological
/// assimilation (liaison before ㅇ, palatalization, ㅎ-drop/aspiration, nasalization,
/// and ㄹ-liquidization).
pub(super) fn romanize_korean(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if is_hangul_syllable(chars[i]) {
            let start = i;
            while i < chars.len() && is_hangul_syllable(chars[i]) {
                i += 1;
            }
            if needs_space_before(&out) && start > 0 && !chars[start - 1].is_whitespace() {
                out.push(' ');
            }
            out.push_str(&romanize_korean_word(&chars[start..i]));
            if i < chars.len() && chars[i].is_ascii_alphanumeric() {
                out.push(' ');
            }
        } else {
            let ch = chars[i];
            if let Some(mapped) = map_punctuation(ch) {
                out.push_str(mapped);
            } else {
                out.push(ch);
            }
            i += 1;
        }
    }

    out
}

fn romanize_korean_word(syllables: &[char]) -> String {
    // Initials: 0=ㄱ 1=ㄲ 2=ㄴ 3=ㄷ 4=ㄸ 5=ㄹ 6=ㅁ 7=ㅂ 8=ㅃ 9=ㅅ 10=ㅆ 11=ㅇ 12=ㅈ 13=ㅉ 14=ㅊ 15=ㅋ 16=ㅌ 17=ㅍ 18=ㅎ
    const INITIALS: [&str; 19] = [
        "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t",
        "p", "h",
    ];
    // Medials: 0=ㅏ 1=ㅐ 2=ㅑ 3=ㅒ 4=ㅓ 5=ㅔ 6=ㅕ 7=ㅖ 8=ㅗ 9=ㅘ 10=ㅙ 11=ㅚ 12=ㅛ 13=ㅜ 14=ㅝ 15=ㅞ 16=ㅟ 17=ㅠ 18=ㅡ 19=ㅢ 20=ㅣ
    const MEDIALS: [&str; 21] = [
        "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo",
        "we", "wi", "yu", "eu", "ui", "i",
    ];
    // Finals: 0=none 1=ㄱ 2=ㄲ 3=ㄳ 4=ㄴ 5=ㄵ 6=ㄶ 7=ㄷ 8=ㄹ 9=ㄺ 10=ㄻ 11=ㄼ 12=ㄽ 13=ㄾ 14=ㄿ 15=ㅀ 16=ㅁ 17=ㅂ 18=ㅄ 19=ㅅ 20=ㅆ 21=ㅇ 22=ㅈ 23=ㅊ 24=ㅋ 25=ㅌ 26=ㅍ 27=ㅎ
    const FINALS: [&str; 28] = [
        "", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p",
        "p", "t", "t", "ng", "t", "t", "k", "t", "p", "t",
    ];

    let mut decomposed: Vec<(usize, usize, usize)> = syllables
        .iter()
        .map(|&ch| {
            let s = (ch as u32 - 0xAC00) as usize;
            (s / (21 * 28), (s % (21 * 28)) / 28, s % 28)
        })
        .collect();

    let mut liquid_onsets = vec![false; decomposed.len()];

    for idx in 0..decomposed.len().saturating_sub(1) {
        let fin = decomposed[idx].2;
        let next_init = decomposed[idx + 1].0;
        let next_med = decomposed[idx + 1].1;
        if fin == 0 {
            continue;
        }

        let is_i_or_y = matches!(next_med, 2 | 3 | 6 | 7 | 12 | 17 | 20);

        // 1. Palatalization: ㄷ/ㅌ + 이/야/여/요/유 -> j/ch
        if next_init == 11 && is_i_or_y {
            if fin == 7 {
                decomposed[idx].2 = 0;
                decomposed[idx + 1].0 = 12; // ㅈ
                continue;
            }
            if fin == 25 {
                decomposed[idx].2 = 0;
                decomposed[idx + 1].0 = 14; // ㅊ
                continue;
            }
        }

        // 2. Liaison before silent ㅇ (next_init == 11)
        if next_init == 11 {
            match fin {
                1 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 0; }   // ㄱ -> g
                2 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 1; }   // ㄲ -> kk
                3 => { decomposed[idx].2 = 1; decomposed[idx + 1].0 = 9; }   // ㄳ -> k+s
                4 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 2; }   // ㄴ -> n
                5 => { decomposed[idx].2 = 4; decomposed[idx + 1].0 = 12; }  // ㄵ -> n+j
                6 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 2; }   // ㄶ -> n (ㅎ drops)
                7 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 3; }   // ㄷ -> d
                8 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 5; }   // ㄹ -> r
                9 => { decomposed[idx].2 = 8; decomposed[idx + 1].0 = 0; }   // ㄺ -> l+g
                10 => { decomposed[idx].2 = 8; decomposed[idx + 1].0 = 6; }  // ㄻ -> l+m
                11 => { decomposed[idx].2 = 8; decomposed[idx + 1].0 = 7; }  // ㄼ -> l+b
                12 => { decomposed[idx].2 = 8; decomposed[idx + 1].0 = 9; }  // ㄽ -> l+s
                13 => { decomposed[idx].2 = 8; decomposed[idx + 1].0 = 16; } // ㄾ -> l+t
                14 => { decomposed[idx].2 = 8; decomposed[idx + 1].0 = 17; } // ㄿ -> l+p
                15 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 5; }  // ㅀ -> r (ㅎ drops)
                16 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 6; }  // ㅁ -> m
                17 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 7; }  // ㅂ -> b
                18 => { decomposed[idx].2 = 17; decomposed[idx + 1].0 = 9; } // ㅄ -> p+s
                19 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 9; }  // ㅅ -> s
                20 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 10; } // ㅆ -> ss
                22 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 12; } // ㅈ -> j
                23 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 14; } // ㅊ -> ch
                24 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 15; } // ㅋ -> k
                25 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 16; } // ㅌ -> t
                26 => { decomposed[idx].2 = 0; decomposed[idx + 1].0 = 17; } // ㅍ -> p
                27 => { decomposed[idx].2 = 0; }                             // ㅎ drops silently (좋아 -> joa)
                _ => {}
            }
            continue;
        }

        // 3. ㅎ aspiration (ㅎ/ㄶ/ㅀ + ㄱ/ㄷ/ㅂ/ㅈ -> ㅋ/ㅌ/ㅍ/ㅊ)
        if matches!(fin, 6 | 15 | 27) && matches!(next_init, 0 | 3 | 7 | 12) {
            decomposed[idx].2 = match fin {
                6 => 4,  // ㄴ stays
                15 => 8, // ㄹ stays
                _ => 0,
            };
            decomposed[idx + 1].0 = match next_init {
                0 => 15,  // ㅋ
                3 => 16,  // ㅌ
                7 => 17,  // ㅍ
                12 => 14, // ㅊ
                _ => next_init,
            };
            continue;
        }

        // Reverse aspiration (ㄱ/ㄷ/ㅂ/ㅈ + ㅎ -> ㅋ/ㅌ/ㅍ/ㅊ)
        if next_init == 18 && matches!(fin, 1 | 7 | 17 | 22) {
            decomposed[idx].2 = 0;
            decomposed[idx + 1].0 = match fin {
                1 => 15,
                7 => 16,
                17 => 17,
                22 => 14,
                _ => next_init,
            };
            continue;
        }

        // 4. Liquidization: ㄹ+ㄹ -> ll, ㄴ+ㄹ -> ll, ㄹ+ㄴ -> ll
        if (fin == 8 && next_init == 5)
            || (fin == 4 && next_init == 5)
            || (fin == 8 && next_init == 2)
        {
            decomposed[idx].2 = 8; // l
            decomposed[idx + 1].0 = 5;
            liquid_onsets[idx + 1] = true;
            continue;
        }

        // 5. Nasal assimilation before ㄴ (2) or ㅁ (6)
        if matches!(next_init, 2 | 6) {
            if matches!(fin, 1 | 2 | 3 | 9 | 24) {
                decomposed[idx].2 = 21; // ㄱ -> ㅇ (ng)
            } else if matches!(fin, 7 | 19 | 20 | 22 | 23 | 25 | 27) {
                decomposed[idx].2 = 4; // ㄷ/ㅅ/ㅆ/ㅈ/ㅊ/ㅌ/ㅎ -> ㄴ (n)
            } else if matches!(fin, 14 | 17 | 18 | 26) {
                decomposed[idx].2 = 16; // ㅂ/ㅍ -> ㅁ (m)
            }
        }
    }

    let mut out = String::with_capacity(decomposed.len() * 4);
    for (idx, &(init, med, fin)) in decomposed.iter().enumerate() {
        if liquid_onsets[idx] {
            out.push('l');
        } else {
            out.push_str(INITIALS[init]);
        }
        out.push_str(MEDIALS[med]);
        out.push_str(FINALS[fin]);
    }
    out
}
