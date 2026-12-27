use encoding_rs::{
    BIG5, EUC_KR, Encoding, GB18030, KOI8_R, SHIFT_JIS, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_874, WINDOWS_1250,
    WINDOWS_1251, WINDOWS_1252, WINDOWS_1253, WINDOWS_1254, WINDOWS_1255, WINDOWS_1256, WINDOWS_1257, WINDOWS_1258,
};

const LOOKED_AT: usize = 4_096;

fn usual(language: &str) -> Option<&'static Encoding> {
    let language = language.to_ascii_lowercase();
    let mut parts = language.split(['-', '_']);
    Some(match parts.next()? {
        "zh" | "zho" | "chi" if parts.any(|part| matches!(part, "tw" | "hk" | "mo" | "hant")) => BIG5,
        "zh" | "zho" | "chi" => GB18030,
        "ja" | "jpn" => SHIFT_JIS,
        "ko" | "kor" => EUC_KR,
        "cs" | "ces" | "cze" | "pl" | "pol" | "hu" | "hun" | "sk" | "slk" | "slo" | "sl" | "slv" | "hr" | "hrv"
        | "bs" | "bos" | "ro" | "ron" | "rum" | "sq" | "sqi" | "alb" => WINDOWS_1250,
        "ru" | "rus" | "uk" | "ukr" | "be" | "bel" | "bg" | "bul" | "mk" | "mkd" | "mac" => WINDOWS_1251,
        "el" | "ell" | "gre" => WINDOWS_1253,
        "tr" | "tur" | "az" | "aze" => WINDOWS_1254,
        "he" | "heb" => WINDOWS_1255,
        "ar" | "ara" | "fa" | "fas" | "per" | "ur" | "urd" => WINDOWS_1256,
        "lt" | "lit" | "lv" | "lav" | "et" | "est" => WINDOWS_1257,
        "vi" | "vie" => WINDOWS_1258,
        "th" | "tha" => WINDOWS_874,
        _ => return None,
    })
}

fn wide(bytes: &[u8]) -> Option<&'static Encoding> {
    let some = bytes.get(..LOOKED_AT).unwrap_or(bytes);
    let (mut first, mut second) = (0_usize, 0_usize);
    for pair in some.chunks_exact(2) {
        first += usize::from(pair.first() == Some(&0));
        second += usize::from(pair.last() == Some(&0));
    }
    let enough = some.len() / 8;
    if second > enough && second > first {
        Some(UTF_16LE)
    } else if first > enough {
        Some(UTF_16BE)
    } else {
        None
    }
}

fn count(bytes: &[u8], is: impl Fn(u8) -> bool) -> usize {
    bytes.iter().filter(|byte| is(**byte)).count()
}

fn guessed(bytes: &[u8]) -> &'static Encoding {
    let high = count(bytes, |byte| byte >= 0x80);
    if high <= count(bytes, |byte| byte.is_ascii_alphabetic()) {
        return WINDOWS_1252;
    }
    if count(bytes, |byte| byte >= 0xC0) * 10 > high * 9 {
        return WINDOWS_1251;
    }
    [GB18030, EUC_KR, SHIFT_JIS]
        .into_iter()
        .find(|encoding| fits(encoding, bytes))
        .unwrap_or(WINDOWS_1252)
}

fn fits(encoding: &'static Encoding, bytes: &[u8]) -> bool {
    encoding
        .decode_without_bom_handling_and_without_replacement(bytes)
        .is_some()
}

fn older_russian(bytes: &[u8]) -> bool {
    count(bytes, |byte| (0xC0..0xE0).contains(&byte)) > count(bytes, |byte| byte >= 0xE0)
}

fn mostly_utf8(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    let lost = text.matches(char::REPLACEMENT_CHARACTER).count();
    lost * 10 < text.chars().filter(|letter| !letter.is_ascii()).count()
}

pub(super) fn text(bytes: &[u8], language: Option<&str>) -> String {
    let encoding = if let Some((marked, _)) = Encoding::for_bom(bytes) {
        marked
    } else if let Some(wide) = wide(bytes) {
        wide
    } else if mostly_utf8(bytes) || bytes.is_ascii() {
        UTF_8
    } else {
        let usual = language.and_then(usual).filter(|encoding| fits(encoding, bytes));
        usual.unwrap_or_else(|| guessed(bytes))
    };
    let encoding = if encoding == WINDOWS_1251 && older_russian(bytes) {
        KOI8_R
    } else {
        encoding
    };
    encoding.decode(bytes).0.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUSSIAN: &str = "Это паром? Нет, это маяк. Он снова горит.";

    fn round(encoding: &'static Encoding, words: &str, language: Option<&str>) {
        let (bytes, _, lost) = encoding.encode(words);
        assert!(!lost, "{} holds {words}", encoding.name());
        assert_eq!(text(&bytes, language), words, "{} {language:?}", encoding.name());
    }

    #[test]
    fn a_language_tells_which_older_encoding_was_meant() {
        round(WINDOWS_1250, "Kto znowu zapalił światło? Żaden z nich.", Some("pl"));
        round(WINDOWS_1251, RUSSIAN, Some("ru"));
        round(KOI8_R, RUSSIAN, Some("rus"));
        round(WINDOWS_1253, "Είναι αυτό το πλοίο;", Some("el"));
        round(WINDOWS_1254, "Işığı kim yaktı? Şu değil.", Some("tr"));
        round(WINDOWS_1255, "מי הדליק את האור", Some("he"));
        round(WINDOWS_1256, "من أشعل الضوء", Some("ar"));
        round(SHIFT_JIS, "あれは渡し船ですか", Some("ja"));
        round(EUC_KR, "저게 배인가요", Some("ko"));
        round(GB18030, "那是渡船吗", Some("zh"));
        round(BIG5, "那是渡船嗎", Some("zh-TW"));
    }

    #[test]
    fn without_a_language_the_letters_tell_as_much_as_they_can() {
        round(WINDOWS_1252, "Où est le phare ? À l’île, déjà.", None);
        round(WINDOWS_1252, "¿Quién encendió la lámpara?", Some("en"));
        round(WINDOWS_1251, RUSSIAN, None);
        round(GB18030, "那是渡船吗，他们说灯又亮了", None);
    }

    #[test]
    fn unicode_is_known_with_or_without_its_mark() {
        let words = "Где паром? 渡船 – “yes”";
        assert_eq!(text(words.as_bytes(), Some("ru")), words);
        assert_eq!(text(&[b"\xEF\xBB\xBF", words.as_bytes()].concat(), None), words);
        let little = "Is that the ferry?".encode_utf16().flat_map(u16::to_le_bytes);
        let little: Vec<u8> = little.collect();
        assert_eq!(text(&little, None), "Is that the ferry?");
        assert_eq!(
            text(&[b"\xFF\xFE", little.as_slice()].concat(), None),
            "Is that the ferry?"
        );
        let big: Vec<u8> = "Is that the ferry?".encode_utf16().flat_map(u16::to_be_bytes).collect();
        assert_eq!(text(&big, None), "Is that the ferry?");
        let hurt = [RUSSIAN.as_bytes(), b" \xFF"].concat();
        assert!(
            text(&hurt, Some("ru")).starts_with(RUSSIAN),
            "one bad byte spoils nothing else"
        );
    }
}
