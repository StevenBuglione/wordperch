mod ebcdic;
mod extended_ascii;

use ebcdic::{
    CP037, CP273, CP277, CP278, CP280, CP284, CP285, CP290, CP297, CP420, CP424, CP500, CP870, CP871, CP918, CP1026,
    CP1047, CP1140, CP1141, CP1142, CP1143, CP1144, CP1145, CP1146, CP1147, CP1148, CP1149,
};
use extended_ascii::{
    CP437, CP775, CP850, CP852, CP855, CP857, CP858, CP860, CP861, CP862, CP863, CP864, CP865, CP866, CP868, CP869,
    CP1250, CP1251, CP1252, CP1253, CP1254, CP1255, CP1256, CP1257, CP1258, ISO8859_1, ISO8859_2, ISO8859_3, ISO8859_4,
    ISO8859_5, ISO8859_6, ISO8859_7, ISO8859_8, ISO8859_9, ISO8859_13, ISO8859_15_FDIS, JIS0201, KOI8_R, TIS620,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Table(pub(super) &'static str);

impl Table {
    pub(super) fn decode(&self, bytes: &[u8]) -> String {
        let chars: Vec<char> = self.0.chars().collect();
        bytes.iter().map(|&b| Self::char_in(&chars, b)).collect()
    }

    pub(super) fn char(&self, byte: u8) -> char {
        Self::char_in(&self.0.chars().collect::<Vec<_>>(), byte)
    }

    fn char_in(chars: &[char], byte: u8) -> char {
        match usize::from(byte).checked_sub(256 - chars.len()) {
            Some(at) => chars.get(at).copied().unwrap_or(char::from(byte)),
            None => char::from(byte),
        }
    }
}

pub(super) fn single_byte(name: &str) -> Option<&'static Table> {
    Some(match name {
        "CP037" | "CSIBM037" | "EBCDIC-CP-CA" | "EBCDIC-CP-NL" | "EBCDIC-CP-US" | "EBCDIC-CP-WT" | "IBM-37"
        | "IBM037" => &CP037,
        "CP1026" | "CSIBM1026" | "IBM-1026" | "IBM1026" => &CP1026,
        "CP273" | "CSIBM273" | "IBM-273" | "IBM273" => &CP273,
        "CP277" | "CSIBM277" | "EBCDIC-CP-DK" | "EBCDIC-CP-NO" | "IBM-277" | "IBM277" => &CP277,
        "CP278" | "CSIBM278" | "EBCDIC-CP-FI" | "EBCDIC-CP-SE" | "IBM-278" | "IBM278" => &CP278,
        "CP280" | "CSIBM280" | "EBCDIC-CP-IT" | "IBM-280" | "IBM280" => &CP280,
        "CP284" | "CSIBM284" | "EBCDIC-CP-ES" | "IBM-284" | "IBM284" => &CP284,
        "CP285" | "CSIBM285" | "EBCDIC-CP-GB" | "IBM-285" | "IBM285" => &CP285,
        "CP290" | "CSIBM290" | "EBCDIC-JP-KANA" | "IBM-290" | "IBM290" => &CP290,
        "CP297" | "CSIBM297" | "EBCDIC-CP-FR" | "IBM-297" | "IBM297" => &CP297,
        "CP420" | "CSIBM420" | "EBCDIC-CP-AR1" | "IBM-420" | "IBM420" => &CP420,
        "CP424" | "CSIBM424" | "EBCDIC-CP-HE" | "IBM-424" | "IBM424" => &CP424,
        "437" | "CP437" | "CSPC8CODEPAGE437" | "IBM-437" | "IBM437" => &CP437,
        "CP500" | "CSIBM500" | "EBCDIC-CP-BE" | "EBCDIC-CP-CH" | "IBM-500" | "IBM500" => &CP500,
        "CP775" | "CSPC775BALTIC" | "IBM-775" | "IBM775" => &CP775,
        "850" | "CP850" | "CSPC850MULTILINGUAL" | "IBM-850" | "IBM850" => &CP850,
        "852" | "CP852" | "CSPCP852" | "IBM-852" | "IBM852" => &CP852,
        "855" | "CP855" | "CSIBM855" | "IBM-855" | "IBM855" => &CP855,
        "857" | "CP857" | "CSIBM857" | "IBM-857" | "IBM857" => &CP857,
        "CCSID00858" | "CP00858" | "IBM-858" | "IBM00858" => &CP858,
        "860" | "CP860" | "CSIBM860" | "IBM-860" | "IBM860" => &CP860,
        "861" | "CP-IS" | "CP861" | "CSIBM861" | "IBM-861" | "IBM861" => &CP861,
        "862" | "CP862" | "CSPC862LATINHEBREW" | "IBM-862" | "IBM862" => &CP862,
        "863" | "CP863" | "CSIBM863" | "IBM-863" | "IBM863" => &CP863,
        "CP864" | "CSIBM864" | "IBM-864" | "IBM864" => &CP864,
        "865" | "CP865" | "CSIBM865" | "IBM-865" | "IBM865" => &CP865,
        "866" | "CP866" | "CSIBM866" | "IBM-866" | "IBM866" => &CP866,
        "CP-AR" | "CP868" | "CSIBM868" | "IBM-868" | "IBM868" => &CP868,
        "CP-GR" | "CP869" | "CSIBM869" | "IBM-869" | "IBM869" => &CP869,
        "CP870" | "CSIBM870" | "EBCDIC-CP-ROECE" | "EBCDIC-CP-YU" | "IBM-870" | "IBM870" => &CP870,
        "CP871" | "CSIBM871" | "EBCDIC-CP-IS" | "IBM-871" | "IBM871" => &CP871,
        "CP918" | "CSIBM918" | "EBCDIC-CP-AR2" | "IBM-918" | "IBM918" => &CP918,
        "CP1047" | "IBM-1047" | "IBM1047" => &CP1047,
        "CCSID01140" | "CP01140" | "IBM-1140" | "IBM01140" => &CP1140,
        "CCSID01141" | "CP01141" | "IBM-1141" | "IBM01141" => &CP1141,
        "CCSID01142" | "CP01142" | "IBM-1142" | "IBM01142" => &CP1142,
        "CCSID01143" | "CP01143" | "IBM-1143" | "IBM01143" => &CP1143,
        "CCSID01144" | "CP01144" | "IBM-1144" | "IBM01144" => &CP1144,
        "CCSID01145" | "CP01145" | "IBM-1145" | "IBM01145" => &CP1145,
        "CCSID01146" | "CP01146" | "IBM-1146" | "IBM01146" => &CP1146,
        "CCSID01147" | "CP01147" | "IBM-1147" | "IBM01147" => &CP1147,
        "CCSID01148" | "CP01148" | "IBM-1148" | "IBM01148" => &CP1148,
        "CCSID01149" | "CP01149" | "IBM-1149" | "IBM01149" => &CP1149,
        "WINDOWS-1250" => &CP1250,
        "WINDOWS-1251" => &CP1251,
        "WINDOWS-1252" => &CP1252,
        "WINDOWS-1253" => &CP1253,
        "WINDOWS-1254" => &CP1254,
        "WINDOWS-1255" => &CP1255,
        "WINDOWS-1256" => &CP1256,
        "WINDOWS-1257" => &CP1257,
        "WINDOWS-1258" => &CP1258,
        "CP819" | "CSISOLATIN1" | "IBM-819" | "IBM819" | "ISO-8859-1" | "ISO-IR-100" | "ISO_8859-1" | "L1"
        | "LATIN1" => &ISO8859_1,
        "ISO-8859-13" => &ISO8859_13,
        "ISO-8859-15" | "ISO_8859-15" | "LATIN-9" => &ISO8859_15_FDIS,
        "CSISOLATIN2" | "ISO-8859-2" | "ISO-IR-101" | "ISO_8859-2" | "L2" | "LATIN2" => &ISO8859_2,
        "CSISOLATIN3" | "ISO-8859-3" | "ISO-IR-109" | "ISO_8859-3" | "L3" | "LATIN3" => &ISO8859_3,
        "CSISOLATIN4" | "ISO-8859-4" | "ISO-IR-110" | "ISO_8859-4" | "L4" | "LATIN4" => &ISO8859_4,
        "CSISOLATINCYRILLIC" | "CYRILLIC" | "ISO-8859-5" | "ISO-IR-144" | "ISO_8859-5" => &ISO8859_5,
        "ARABIC" | "ASMO-708" | "CSISOLATINARABIC" | "ECMA-114" | "ISO-8859-6" | "ISO-IR-127" | "ISO_8859-6" => {
            &ISO8859_6
        }
        "CSISOLATINGREEK" | "ECMA-118" | "ELOT_928" | "GREEK" | "GREEK8" | "ISO-8859-7" | "ISO-IR-126"
        | "ISO_8859-7" => &ISO8859_7,
        "CSISOLATINHEBREW" | "HEBREW" | "ISO-8859-8" | "ISO-8859-8-I" | "ISO-IR-138" | "ISO_8859-8" => &ISO8859_8,
        "CSISOLATIN5" | "ISO-8859-9" | "ISO-IR-148" | "ISO_8859-9" | "L5" | "LATIN5" => &ISO8859_9,
        "CSISO13JISC6220JP" | "X0201" => &JIS0201,
        "CSKOI8R" | "KOI8-R" => &KOI8_R,
        "TIS-620" => &TIS620,
        _ => return None,
    })
}
