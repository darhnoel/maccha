//! Script detection for font resolution.
//!
//! The resolver only needs to know which per-script preference list to try
//! for a grapheme. Han ideographs are shared by Japanese, Chinese and Korean,
//! so a Han grapheme takes the script the whole label suggests
//! ([`label_hint`]): any kana means Japanese, else any Hangul means Korean,
//! else Chinese. CJK punctuation and fullwidth forms follow the same hint, so
//! a Chinese label's `，` resolves with its ideographs.

/// The scripts that have a font preference list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Script {
    Khmer,
    Thai,
    Lao,
    Japanese,
    Chinese,
    Korean,
    Other,
}

/// The script's name in warnings.
pub(crate) fn script_name(s: Script) -> &'static str {
    match s {
        Script::Khmer => "Khmer",
        Script::Thai => "Thai",
        Script::Lao => "Lao",
        Script::Japanese => "Japanese",
        Script::Chinese => "Chinese",
        Script::Korean => "Korean",
        Script::Other => "Unknown",
    }
}

/// The script a whole label suggests for its Han ideographs: any kana gives
/// `Japanese`; else any Hangul gives `Korean`; else any Han gives `Chinese`;
/// else `Other`.
pub(crate) fn label_hint(text: &str) -> Script {
    if text.chars().any(is_kana) {
        Script::Japanese
    } else if text.chars().any(is_hangul) {
        Script::Korean
    } else if text.chars().any(is_han) {
        Script::Chinese
    } else {
        Script::Other
    }
}

/// The script of one grapheme cluster, from its first char. Han takes `hint`,
/// or `Chinese` when the hint is not a CJK script; CJK punctuation and
/// fullwidth forms take a CJK `hint`, else they are `Other`.
pub(crate) fn script_of(grapheme: &str, hint: Script) -> Script {
    let Some(ch) = grapheme.chars().next() else {
        return Script::Other;
    };
    let cjk_hint = matches!(hint, Script::Japanese | Script::Chinese | Script::Korean);
    match ch {
        '\u{1780}'..='\u{17FF}' | '\u{19E0}'..='\u{19FF}' => Script::Khmer,
        '\u{0E00}'..='\u{0E7F}' => Script::Thai,
        '\u{0E80}'..='\u{0EFF}' => Script::Lao,
        _ if is_kana(ch) => Script::Japanese,
        _ if is_hangul(ch) => Script::Korean,
        _ if is_han(ch) => {
            if cjk_hint {
                hint
            } else {
                Script::Chinese
            }
        }
        _ if cjk_hint && is_cjk_common(ch) => hint,
        _ => Script::Other,
    }
}

/// The families to try, in order, for a script (resolution step 2).
pub(crate) fn preference_list(s: Script) -> &'static [&'static str] {
    match s {
        Script::Khmer => &[
            "Noto Sans Khmer",
            "Khmer OS System",
            "Khmer OS",
            "Khmer Sangam MN",
            "Khmer MN",
            "Leelawadee UI",
            "Khmer UI",
        ],
        Script::Japanese => &[
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Yu Gothic",
            "Noto Sans CJK JP",
            "Noto Sans JP",
            "Source Han Sans JP",
            "Meiryo",
            "MS Gothic",
        ],
        Script::Chinese => &[
            "PingFang SC",
            "Hiragino Sans GB",
            "Microsoft YaHei",
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "Source Han Sans SC",
            "SimHei",
        ],
        Script::Korean => &[
            "Apple SD Gothic Neo",
            "Malgun Gothic",
            "Noto Sans CJK KR",
            "Noto Sans KR",
            "Source Han Sans KR",
            "Nanum Gothic",
        ],
        Script::Thai => &[
            "Noto Sans Thai",
            "Thonburi",
            "Leelawadee UI",
            "Leelawadee",
            "Tahoma",
            "Sukhumvit Set",
        ],
        // Lao fonts only: a font that merely covers Lao (Arial Unicode MS)
        // cannot place its vowel marks.
        Script::Lao => &[
            "Noto Sans Lao",
            "Noto Sans Lao Looped",
            "Lao Sangam MN",
            "Lao MN",
            "Phetsarath OT",
            "Saysettha OT",
            "Lao UI",
            "Leelawadee UI",
        ],
        Script::Other => &[],
    }
}

/// Hiragana and Katakana letters. The marks shared by both (U+3099–U+309C,
/// U+30A0, U+30FB, U+30FC) are CJK common, not kana.
fn is_kana(ch: char) -> bool {
    matches!(
        ch,
        '\u{3041}'..='\u{3096}'
            | '\u{309D}'..='\u{309F}'
            | '\u{30A1}'..='\u{30FA}'
            | '\u{30FD}'..='\u{30FF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{32D0}'..='\u{32FE}'
            | '\u{FF66}'..='\u{FF6F}'
            | '\u{FF71}'..='\u{FF9D}'
            | '\u{1AFF0}'..='\u{1B16F}'
    )
}

fn is_hangul(ch: char) -> bool {
    matches!(
        ch,
        '\u{1100}'..='\u{11FF}'
            | '\u{3131}'..='\u{318E}'
            | '\u{3200}'..='\u{321E}'
            | '\u{3260}'..='\u{327E}'
            | '\u{A960}'..='\u{A97F}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{D7B0}'..='\u{D7FF}'
            | '\u{FFA0}'..='\u{FFDC}'
    )
}

fn is_han(ch: char) -> bool {
    matches!(
        ch,
        '\u{2E80}'..='\u{2FDF}'
            | '\u{3005}'
            | '\u{3007}'
            | '\u{3021}'..='\u{3029}'
            | '\u{3038}'..='\u{303B}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{3FFFD}'
    )
}

/// CJK punctuation, symbols and fullwidth forms shared by the CJK scripts.
fn is_cjk_common(ch: char) -> bool {
    matches!(
        ch,
        '\u{3000}'..='\u{303F}'
            | '\u{3099}'..='\u{309C}'
            | '\u{30A0}'
            | '\u{30FB}'..='\u{30FC}'
            | '\u{3190}'..='\u{31EF}'
            | '\u{3200}'..='\u{33FF}'
            | '\u{FE10}'..='\u{FE1F}'
            | '\u{FE30}'..='\u{FE4F}'
            | '\u{FF00}'..='\u{FFEF}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_names_match_the_warning_contract() {
        let names: Vec<_> = [
            Script::Khmer,
            Script::Thai,
            Script::Lao,
            Script::Japanese,
            Script::Chinese,
            Script::Korean,
            Script::Other,
        ]
        .into_iter()
        .map(script_name)
        .collect();
        assert_eq!(
            names,
            [
                "Khmer", "Thai", "Lao", "Japanese", "Chinese", "Korean", "Unknown"
            ]
        );
    }

    #[test]
    fn label_hint_prefers_kana_then_hangul_then_han() {
        assert_eq!(label_hint("漢字とかな"), Script::Japanese);
        assert_eq!(label_hint("カタカナ"), Script::Japanese);
        assert_eq!(label_hint("한국어 漢字"), Script::Korean);
        assert_eq!(label_hint("한국어 漢字 かな"), Script::Japanese);
        assert_eq!(label_hint("你好世界"), Script::Chinese);
        assert_eq!(label_hint("ចូល login"), Script::Other);
        assert_eq!(label_hint(""), Script::Other);
        // The prolonged sound mark and middle dot are shared, not kana.
        assert_eq!(label_hint("中文ー・"), Script::Chinese);
    }

    #[test]
    fn script_of_classifies_each_script() {
        let other = Script::Other;
        assert_eq!(script_of("ក", other), Script::Khmer);
        assert_eq!(script_of("ប្", other), Script::Khmer);
        assert_eq!(script_of("ไ", other), Script::Thai);
        assert_eq!(script_of("ສ", other), Script::Lao);
        assert_eq!(script_of("ດີ", other), Script::Lao);
        assert_eq!(script_of("ໂ", other), Script::Lao);
        assert_eq!(script_of("と", other), Script::Japanese);
        assert_eq!(script_of("ア", other), Script::Japanese);
        assert_eq!(script_of("ｱ", other), Script::Japanese);
        assert_eq!(script_of("한", other), Script::Korean);
        assert_eq!(script_of("a", other), Script::Other);
        assert_eq!(script_of("e\u{301}", other), Script::Other);
        assert_eq!(script_of("👍🏽", other), Script::Other);
    }

    #[test]
    fn script_of_han_takes_the_hint() {
        assert_eq!(script_of("漢", Script::Japanese), Script::Japanese);
        assert_eq!(script_of("漢", Script::Korean), Script::Korean);
        assert_eq!(script_of("漢", Script::Chinese), Script::Chinese);
        assert_eq!(script_of("漢", Script::Other), Script::Chinese);
        assert_eq!(script_of("々", Script::Japanese), Script::Japanese);
    }

    #[test]
    fn script_of_cjk_punctuation_takes_only_a_cjk_hint() {
        assert_eq!(script_of("、", Script::Japanese), Script::Japanese);
        assert_eq!(script_of("ー", Script::Japanese), Script::Japanese);
        assert_eq!(script_of("，", Script::Chinese), Script::Chinese);
        assert_eq!(script_of("？", Script::Korean), Script::Korean);
        assert_eq!(script_of("？", Script::Other), Script::Other);
    }

    #[test]
    fn preference_lists_are_copied_from_the_plan() {
        assert_eq!(
            preference_list(Script::Khmer),
            [
                "Noto Sans Khmer",
                "Khmer OS System",
                "Khmer OS",
                "Khmer Sangam MN",
                "Khmer MN",
                "Leelawadee UI",
                "Khmer UI",
            ]
        );
        assert_eq!(
            preference_list(Script::Japanese),
            [
                "Hiragino Sans",
                "Hiragino Kaku Gothic ProN",
                "Yu Gothic",
                "Noto Sans CJK JP",
                "Noto Sans JP",
                "Source Han Sans JP",
                "Meiryo",
                "MS Gothic",
            ]
        );
        assert_eq!(
            preference_list(Script::Chinese),
            [
                "PingFang SC",
                "Hiragino Sans GB",
                "Microsoft YaHei",
                "Noto Sans CJK SC",
                "Noto Sans SC",
                "Source Han Sans SC",
                "SimHei",
            ]
        );
        assert_eq!(
            preference_list(Script::Korean),
            [
                "Apple SD Gothic Neo",
                "Malgun Gothic",
                "Noto Sans CJK KR",
                "Noto Sans KR",
                "Source Han Sans KR",
                "Nanum Gothic",
            ]
        );
        assert_eq!(
            preference_list(Script::Thai),
            [
                "Noto Sans Thai",
                "Thonburi",
                "Leelawadee UI",
                "Leelawadee",
                "Tahoma",
                "Sukhumvit Set",
            ]
        );
        assert!(preference_list(Script::Other).is_empty());
    }
}

#[cfg(test)]
mod lao_tests {
    use super::*;

    /// Lao goes to Lao fonts, never to whatever font merely covers it (such
    /// as Arial Unicode MS, which has the glyphs but cannot place the vowel
    /// marks).
    #[test]
    fn lao_has_its_own_preference_list() {
        let list = preference_list(Script::Lao);
        assert_eq!(list.first(), Some(&"Noto Sans Lao"));
        assert!(list.contains(&"Lao Sangam MN"));
        assert!(list.contains(&"Lao MN"));
        assert!(!list.contains(&"Arial Unicode MS"));
    }
}
