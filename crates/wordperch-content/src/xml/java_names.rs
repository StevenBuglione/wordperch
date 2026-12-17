//! Generated from JDK 17: every charset name and alias `Charset.forName` knows, and the tables of the
//! single-byte charsets Xerces's own map does not name (decoded a byte at a time, U+FFFD where Java has none).

use super::charsets::Table;

/// Each Java charset's canonical name and its aliases.
#[rustfmt::skip]
const CHARSETS: &[(&str, &[&str])] = &[
    ("Big5", &["csBig5"]),
    ("Big5-HKSCS", &["Big5_HKSCS", "big5-hkscs", "big5hk", "big5hkscs"]),
    ("CESU-8", &["CESU8", "csCESU-8"]),
    ("EUC-JP", &["Extended_UNIX_Code_Packed_Format_for_Japanese", "csEUCPkdFmtjapanese", "euc_jp", "eucjis", "eucjp", "x-euc-jp", "x-eucjp"]),
    ("EUC-KR", &["5601", "csEUCKR", "euc_kr", "euckr", "ks_c_5601-1987", "ksc5601", "ksc5601-1987", "ksc5601_1987", "ksc_5601"]),
    ("GB18030", &["gb18030-2022"]),
    ("GB2312", &["EUC_CN", "euc-cn", "euccn", "gb2312", "gb2312-1980", "gb2312-80", "x-EUC-CN"]),
    ("GBK", &["CP936", "windows-936"]),
    ("IBM-Thai", &["838", "cp838", "ibm-838", "ibm838"]),
    ("IBM00858", &["858", "PC-Multilingual-850+euro", "ccsid00858", "cp00858", "cp858", "ibm-858", "ibm858"]),
    ("IBM01140", &["1140", "ccsid01140", "cp01140", "cp1140", "ebcdic-us-037+euro", "ibm-1140", "ibm1140"]),
    ("IBM01141", &["1141", "ccsid01141", "cp01141", "cp1141", "ebcdic-de-273+euro", "ibm-1141", "ibm1141"]),
    ("IBM01142", &["1142", "ccsid01142", "cp01142", "cp1142", "ebcdic-dk-277+euro", "ebcdic-no-277+euro", "ibm-1142", "ibm1142"]),
    ("IBM01143", &["1143", "ccsid01143", "cp01143", "cp1143", "ebcdic-fi-278+euro", "ebcdic-se-278+euro", "ibm-1143", "ibm1143"]),
    ("IBM01144", &["1144", "ccsid01144", "cp01144", "cp1144", "ebcdic-it-280+euro", "ibm-1144", "ibm1144"]),
    ("IBM01145", &["1145", "ccsid01145", "cp01145", "cp1145", "ebcdic-es-284+euro", "ibm-1145", "ibm1145"]),
    ("IBM01146", &["1146", "ccsid01146", "cp01146", "cp1146", "ebcdic-gb-285+euro", "ibm-1146", "ibm1146"]),
    ("IBM01147", &["1147", "ccsid01147", "cp01147", "cp1147", "ebcdic-fr-277+euro", "ibm-1147", "ibm1147"]),
    ("IBM01148", &["1148", "ccsid01148", "cp01148", "cp1148", "ebcdic-international-500+euro", "ibm-1148", "ibm1148"]),
    ("IBM01149", &["1149", "ccsid01149", "cp01149", "cp1149", "ebcdic-s-871+euro", "ibm-1149", "ibm1149"]),
    ("IBM037", &["037", "cp037", "cpibm37", "cs-ebcdic-cp-ca", "cs-ebcdic-cp-nl", "cs-ebcdic-cp-us", "cs-ebcdic-cp-wt", "csIBM037", "ebcdic-cp-ca", "ebcdic-cp-nl", "ebcdic-cp-us", "ebcdic-cp-wt", "ibm-037", "ibm-37", "ibm037"]),
    ("IBM1026", &["1026", "cp1026", "ibm-1026", "ibm1026"]),
    ("IBM1047", &["1047", "cp1047", "ibm-1047"]),
    ("IBM273", &["273", "cp273", "ibm-273", "ibm273"]),
    ("IBM277", &["277", "cp277", "ibm-277", "ibm277"]),
    ("IBM278", &["278", "cp278", "csIBM278", "ebcdic-cp-se", "ebcdic-sv", "ibm-278", "ibm278"]),
    ("IBM280", &["280", "cp280", "ibm-280", "ibm280"]),
    ("IBM284", &["284", "cp284", "cpibm284", "csIBM284", "ibm-284", "ibm284"]),
    ("IBM285", &["285", "cp285", "cpibm285", "csIBM285", "ebcdic-cp-gb", "ebcdic-gb", "ibm-285", "ibm285"]),
    ("IBM290", &["290", "EBCDIC-JP-kana", "cp290", "csIBM290", "ibm-290", "ibm290"]),
    ("IBM297", &["297", "cp297", "cpibm297", "csIBM297", "ebcdic-cp-fr", "ibm-297", "ibm297"]),
    ("IBM420", &["420", "cp420", "csIBM420", "ebcdic-cp-ar1", "ibm-420", "ibm420"]),
    ("IBM424", &["424", "cp424", "csIBM424", "ebcdic-cp-he", "ibm-424", "ibm424"]),
    ("IBM437", &["437", "cp437", "cspc8codepage437", "ibm-437", "ibm437", "windows-437"]),
    ("IBM500", &["500", "cp500", "csIBM500", "ebcdic-cp-bh", "ebcdic-cp-ch", "ibm-500", "ibm500"]),
    ("IBM775", &["775", "cp775", "ibm-775", "ibm775"]),
    ("IBM850", &["850", "cp850", "cspc850multilingual", "ibm-850", "ibm850"]),
    ("IBM852", &["852", "cp852", "csPCp852", "ibm-852", "ibm852"]),
    ("IBM855", &["855", "cp855", "cspcp855", "ibm-855", "ibm855"]),
    ("IBM857", &["857", "cp857", "csIBM857", "ibm-857", "ibm857"]),
    ("IBM860", &["860", "cp860", "csIBM860", "ibm-860", "ibm860"]),
    ("IBM861", &["861", "cp-is", "cp861", "csIBM861", "ibm-861", "ibm861"]),
    ("IBM862", &["862", "cp862", "csIBM862", "cspc862latinhebrew", "ibm-862", "ibm862"]),
    ("IBM863", &["863", "cp863", "csIBM863", "ibm-863", "ibm863"]),
    ("IBM864", &["864", "cp864", "csIBM864", "ibm-864", "ibm864"]),
    ("IBM865", &["865", "cp865", "csIBM865", "ibm-865", "ibm865"]),
    ("IBM866", &["866", "cp866", "csIBM866", "ibm-866", "ibm866"]),
    ("IBM868", &["868", "cp-ar", "cp868", "csIBM868", "ibm-868", "ibm868"]),
    ("IBM869", &["869", "cp-gr", "cp869", "csIBM869", "ibm-869", "ibm869"]),
    ("IBM870", &["870", "cp870", "csIBM870", "ebcdic-cp-roece", "ebcdic-cp-yu", "ibm-870", "ibm870"]),
    ("IBM871", &["871", "cp871", "csIBM871", "ebcdic-cp-is", "ibm-871", "ibm871"]),
    ("IBM918", &["918", "cp918", "ebcdic-cp-ar2", "ibm-918"]),
    ("ISO-2022-CN", &["ISO2022CN", "csISO2022CN"]),
    ("ISO-2022-JP", &["csISO2022JP", "csjisencoding", "iso2022jp", "jis", "jis_encoding"]),
    ("ISO-2022-JP-2", &["csISO2022JP2", "iso2022jp2"]),
    ("ISO-2022-KR", &["ISO2022KR", "csISO2022KR"]),
    ("ISO-8859-1", &["819", "8859_1", "IBM-819", "IBM819", "ISO8859-1", "ISO8859_1", "ISO_8859-1", "ISO_8859-1:1987", "ISO_8859_1", "cp819", "csISOLatin1", "iso-ir-100", "l1", "latin1"]),
    ("ISO-8859-13", &["8859_13", "ISO8859-13", "iso8859_13", "iso_8859-13"]),
    ("ISO-8859-15", &["8859_15", "923", "IBM-923", "IBM923", "ISO-8859-15", "ISO8859-15", "ISO8859_15", "ISO8859_15_FDIS", "ISO_8859-15", "L9", "LATIN0", "LATIN9", "Latin-9", "cp923", "csISO885915", "csISOlatin0", "csISOlatin9"]),
    ("ISO-8859-16", &["ISO8859_16", "ISO_8859-16", "ISO_8859-16:2001", "csISO885916", "iso-ir-226", "l10", "latin10"]),
    ("ISO-8859-2", &["8859_2", "912", "ISO8859-2", "ISO_8859-2", "ISO_8859-2:1987", "cp912", "csISOLatin2", "ibm-912", "ibm912", "iso-ir-101", "iso8859_2", "l2", "latin2"]),
    ("ISO-8859-3", &["8859_3", "913", "ISO8859-3", "ISO_8859-3", "ISO_8859-3:1988", "cp913", "csISOLatin3", "ibm-913", "ibm913", "iso-ir-109", "iso8859_3", "l3", "latin3"]),
    ("ISO-8859-4", &["8859_4", "914", "ISO_8859-4", "ISO_8859-4:1988", "cp914", "csISOLatin4", "ibm-914", "ibm914", "iso-ir-110", "iso8859-4", "iso8859_4", "l4", "latin4"]),
    ("ISO-8859-5", &["8859_5", "915", "ISO8859-5", "ISO_8859-5", "ISO_8859-5:1988", "cp915", "csISOLatinCyrillic", "cyrillic", "ibm-915", "ibm915", "iso-ir-144", "iso8859_5"]),
    ("ISO-8859-6", &["1089", "8859_6", "ASMO-708", "ECMA-114", "ISO8859-6", "ISO_8859-6", "ISO_8859-6:1987", "arabic", "cp1089", "csISOLatinArabic", "ibm-1089", "ibm1089", "iso-ir-127", "iso8859_6"]),
    ("ISO-8859-7", &["813", "8859_7", "ECMA-118", "ELOT_928", "ISO_8859-7", "ISO_8859-7:1987", "cp813", "csISOLatinGreek", "greek", "greek8", "ibm-813", "ibm813", "iso-ir-126", "iso8859-7", "iso8859_7", "sun_eu_greek"]),
    ("ISO-8859-8", &["8859_8", "916", "ISO8859-8", "ISO_8859-8", "ISO_8859-8:1988", "cp916", "csISOLatinHebrew", "hebrew", "ibm-916", "ibm916", "iso-ir-138", "iso8859_8"]),
    ("ISO-8859-9", &["8859_9", "920", "ISO8859-9", "ISO_8859-9", "ISO_8859-9:1989", "cp920", "csISOLatin5", "ibm-920", "ibm920", "iso-ir-148", "iso8859_9", "l5", "latin5"]),
    ("JIS_X0201", &["JIS0201", "JIS_X0201", "X0201", "csHalfWidthKatakana"]),
    ("JIS_X0212-1990", &["JIS0212", "csISO159JISX02121990", "iso-ir-159", "jis_x0212-1990", "x0212"]),
    ("KOI8-R", &["cskoi8r", "koi8", "koi8_r"]),
    ("KOI8-U", &["koi8_u"]),
    ("Shift_JIS", &["csShiftJIS", "ms_kanji", "shift-jis", "shift_jis", "sjis", "x-sjis"]),
    ("TIS-620", &["tis620", "tis620.2533"]),
    ("US-ASCII", &["646", "ANSI_X3.4-1968", "ANSI_X3.4-1986", "ASCII", "IBM367", "ISO646-US", "ISO_646.irv:1991", "ascii7", "cp367", "csASCII", "default", "iso-ir-6", "iso_646.irv:1983", "us"]),
    ("UTF-16", &["UTF_16", "UnicodeBig", "unicode", "utf16"]),
    ("UTF-16BE", &["ISO-10646-UCS-2", "UTF_16BE", "UnicodeBigUnmarked", "X-UTF-16BE"]),
    ("UTF-16LE", &["UTF_16LE", "UnicodeLittleUnmarked", "X-UTF-16LE"]),
    ("UTF-32", &["UTF32", "UTF_32"]),
    ("UTF-32BE", &["UTF_32BE", "X-UTF-32BE"]),
    ("UTF-32LE", &["UTF_32LE", "X-UTF-32LE"]),
    ("UTF-8", &["UTF8", "unicode-1-1-utf-8"]),
    ("windows-1250", &["cp1250", "cp5346"]),
    ("windows-1251", &["ansi-1251", "cp1251", "cp5347"]),
    ("windows-1252", &["cp1252", "cp5348", "ibm-1252", "ibm1252"]),
    ("windows-1253", &["cp1253", "cp5349"]),
    ("windows-1254", &["cp1254", "cp5350"]),
    ("windows-1255", &["cp1255"]),
    ("windows-1256", &["cp1256"]),
    ("windows-1257", &["cp1257", "cp5353"]),
    ("windows-1258", &["cp1258"]),
    ("windows-31j", &["MS932", "csWindows31J", "windows-932"]),
    ("x-Big5-HKSCS-2001", &["Big5_HKSCS_2001", "big5-hkscs-2001", "big5-hkscs:unicode3.0", "big5hk-2001", "big5hkscs-2001"]),
    ("x-Big5-Solaris", &["Big5_Solaris"]),
    ("x-euc-jp-linux", &["euc-jp-linux", "euc_jp_linux"]),
    ("x-EUC-TW", &["EUC-TW", "cns11643", "euc_tw", "euctw"]),
    ("x-eucJP-Open", &["EUC_JP_Solaris", "eucJP-open"]),
    ("x-IBM1006", &["1006", "cp1006", "ibm-1006", "ibm1006"]),
    ("x-IBM1025", &["1025", "cp1025", "ibm-1025", "ibm1025"]),
    ("x-IBM1046", &["1046", "cp1046", "ibm-1046", "ibm1046"]),
    ("x-IBM1097", &["1097", "cp1097", "ibm-1097", "ibm1097"]),
    ("x-IBM1098", &["1098", "cp1098", "ibm-1098", "ibm1098"]),
    ("x-IBM1112", &["1112", "cp1112", "ibm-1112", "ibm1112"]),
    ("x-IBM1122", &["1122", "cp1122", "ibm-1122", "ibm1122"]),
    ("x-IBM1123", &["1123", "cp1123", "ibm-1123", "ibm1123"]),
    ("x-IBM1124", &["1124", "cp1124", "ibm-1124", "ibm1124"]),
    ("x-IBM1129", &["1129", "cp1129", "ibm-1129", "ibm1129"]),
    ("x-IBM1166", &["1166", "cp1166", "ibm-1166", "ibm1166"]),
    ("x-IBM1364", &["1364", "cp1364", "ibm-1364", "ibm1364"]),
    ("x-IBM1381", &["1381", "cp1381", "ibm-1381", "ibm1381"]),
    ("x-IBM1383", &["1383", "cp1383", "cpeuccn", "ibm-1383", "ibm-euccn", "ibm1383", "ibmeuccn"]),
    ("x-IBM29626C", &["29626c", "cp29626c", "ibm-29626c", "ibm-eucjp", "ibm29626c"]),
    ("x-IBM300", &["300", "cp300", "ibm-300", "ibm300"]),
    ("x-IBM33722", &["33722", "cp33722", "ibm-33722", "ibm-33722_vascii_vpua", "ibm-5050", "ibm33722"]),
    ("x-IBM737", &["737", "cp737", "ibm-737", "ibm737"]),
    ("x-IBM833", &["833", "cp833", "ibm-833", "ibm833"]),
    ("x-IBM834", &["834", "cp834", "ibm-834", "ibm834"]),
    ("x-IBM856", &["856", "cp856", "ibm-856", "ibm856"]),
    ("x-IBM874", &["874", "cp874", "ibm-874", "ibm874"]),
    ("x-IBM875", &["875", "cp875", "ibm-875", "ibm875"]),
    ("x-IBM921", &["921", "cp921", "ibm-921", "ibm921"]),
    ("x-IBM922", &["922", "cp922", "ibm-922", "ibm922"]),
    ("x-IBM930", &["930", "cp930", "ibm-930", "ibm930"]),
    ("x-IBM933", &["933", "cp933", "ibm-933", "ibm933"]),
    ("x-IBM935", &["935", "cp935", "ibm-935", "ibm935"]),
    ("x-IBM937", &["937", "cp937", "ibm-937", "ibm937"]),
    ("x-IBM939", &["939", "cp939", "ibm-939", "ibm939"]),
    ("x-IBM942", &["942", "cp942", "ibm-942", "ibm942"]),
    ("x-IBM942C", &["932", "942C", "cp932", "cp942C", "ibm-932", "ibm-942C", "ibm932", "ibm942C", "x-ibm932"]),
    ("x-IBM943", &["943", "cp943", "ibm-943", "ibm943"]),
    ("x-IBM943C", &["943C", "cp943C", "ibm-943C", "ibm943C"]),
    ("x-IBM948", &["948", "cp948", "ibm-948", "ibm948"]),
    ("x-IBM949", &["949", "cp949", "ibm-949", "ibm949"]),
    ("x-IBM949C", &["949C", "cp949C", "ibm-949C", "ibm949C"]),
    ("x-IBM950", &["950", "cp950", "ibm-950", "ibm950"]),
    ("x-IBM964", &["964", "cp964", "ibm-964", "ibm-euctw", "ibm964"]),
    ("x-IBM970", &["970", "cp970", "ibm-970", "ibm-eucKR", "ibm970"]),
    ("x-ISCII91", &["ISCII91", "ST_SEV_358-88", "csISO153GOST1976874", "iscii", "iso-ir-153"]),
    ("x-ISO-2022-CN-CNS", &["ISO-2022-CN-CNS", "ISO2022CN_CNS"]),
    ("x-ISO-2022-CN-GB", &["ISO-2022-CN-GB", "ISO2022CN_GB"]),
    ("x-iso-8859-11", &["iso-8859-11", "iso8859_11"]),
    ("x-JIS0208", &["JIS0208", "JIS_C6226-1983", "JIS_X0208-1983", "csISO87JISX0208", "iso-ir-87", "x0208"]),
    ("x-JISAutoDetect", &["JISAutoDetect"]),
    ("x-Johab", &["johab", "ksc5601-1992", "ksc5601_1992", "ms1361"]),
    ("x-MacArabic", &["MacArabic"]),
    ("x-MacCentralEurope", &["MacCentralEurope"]),
    ("x-MacCroatian", &["MacCroatian"]),
    ("x-MacCyrillic", &["MacCyrillic"]),
    ("x-MacDingbat", &["MacDingbat"]),
    ("x-MacGreek", &["MacGreek"]),
    ("x-MacHebrew", &["MacHebrew"]),
    ("x-MacIceland", &["MacIceland"]),
    ("x-MacRoman", &["MacRoman"]),
    ("x-MacRomania", &["MacRomania"]),
    ("x-MacSymbol", &["MacSymbol"]),
    ("x-MacThai", &["MacThai"]),
    ("x-MacTurkish", &["MacTurkish"]),
    ("x-MacUkraine", &["MacUkraine"]),
    ("x-MS932_0213", &["MS932-0213", "MS932:2004", "MS932_0213", "windows-932-0213", "windows-932:2004"]),
    ("x-MS950-HKSCS", &["MS950_HKSCS"]),
    ("x-MS950-HKSCS-XP", &["MS950_HKSCS_XP"]),
    ("x-mswin-936", &["ms936", "ms_936"]),
    ("x-PCK", &["pck"]),
    ("x-SJIS_0213", &["shift_jis:2004", "shift_jis_0213:2004", "sjis-0213", "sjis:2004", "sjis_0213", "sjis_0213:2004"]),
    ("x-UTF-16LE-BOM", &["UnicodeLittle"]),
    ("X-UTF-32BE-BOM", &["UTF-32BE-BOM", "UTF_32BE_BOM"]),
    ("X-UTF-32LE-BOM", &["UTF-32LE-BOM", "UTF_32LE_BOM"]),
    ("x-windows-50220", &["cp50220", "ms50220"]),
    ("x-windows-50221", &["cp50221", "ms50221"]),
    ("x-windows-874", &["ms-874", "ms874", "windows-874"]),
    ("x-windows-949", &["ms949", "ms_949", "windows-949", "windows949"]),
    ("x-windows-950", &["ms950", "windows-950"]),
    ("x-windows-iso2022jp", &["windows-iso2022jp"]),
];

/// The canonical name of the Java charset a name or alias stands for, in any case.
pub(super) fn canonical(name: &str) -> Option<&'static str> {
    CHARSETS
        .iter()
        .find(|(canonical, aliases)| {
            canonical.eq_ignore_ascii_case(name) || aliases.iter().any(|a| a.eq_ignore_ascii_case(name))
        })
        .map(|(canonical, _)| *canonical)
}

/// `IBM-Thai`.
#[rustfmt::skip]
const IBM_THAI: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{A}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{A0}\u{E01}\u{E02}\u{E03}\u{E04}\u{E05}\u{E06}\u{E07}[\u{A2}.<(+|",
    "&\u{E48}\u{E08}\u{E09}\u{E0A}\u{E0B}\u{E0C}\u{E0D}\u{E0E}]!$*);\u{AC}",
    "-/\u{E0F}\u{E10}\u{E11}\u{E12}\u{E13}\u{E14}\u{E15}^\u{A6},%_>?",
    "\u{E3F}\u{E4E}\u{E16}\u{E17}\u{E18}\u{E19}\u{E1A}\u{E1B}\u{E1C}`:#@'=\u{22}",
    "\u{E4F}abcdefghi\u{E1D}\u{E1E}\u{E1F}\u{E20}\u{E21}\u{E22}",
    "\u{E5A}jklmnopqr\u{E23}\u{E24}\u{E25}\u{E26}\u{E27}\u{E28}",
    "\u{E5B}~stuvwxyz\u{E29}\u{E2A}\u{E2B}\u{E2C}\u{E2D}\u{E2E}",
    "\u{E50}\u{E51}\u{E52}\u{E53}\u{E54}\u{E55}\u{E56}\u{E57}\u{E58}\u{E59}\u{E2F}\u{E30}\u{E31}\u{E32}\u{E33}\u{E34}",
    "{ABCDEFGHI\u{E49}\u{E35}\u{E36}\u{E37}\u{E38}\u{E39}",
    "}JKLMNOPQR\u{E3A}\u{E40}\u{E41}\u{E42}\u{E43}\u{E44}",
    "\u{5C}\u{E4A}STUVWXYZ\u{E45}\u{E46}\u{E47}\u{E48}\u{E49}\u{E4A}",
    "0123456789\u{E4B}\u{E4C}\u{E4D}\u{E4B}\u{E4C}\u{9F}",
));

/// `ISO-8859-16`.
#[rustfmt::skip]
const ISO_8859_16: Table = Table(concat!(
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}",
    "\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}",
    "\u{A0}\u{104}\u{105}\u{141}\u{20AC}\u{201E}\u{160}\u{A7}\u{161}\u{A9}\u{218}\u{AB}\u{179}\u{AD}\u{17A}\u{17B}",
    "\u{B0}\u{B1}\u{10C}\u{142}\u{17D}\u{201D}\u{B6}\u{B7}\u{17E}\u{10D}\u{219}\u{BB}\u{152}\u{153}\u{178}\u{17C}",
    "\u{C0}\u{C1}\u{C2}\u{102}\u{C4}\u{106}\u{C6}\u{C7}\u{C8}\u{C9}\u{CA}\u{CB}\u{CC}\u{CD}\u{CE}\u{CF}",
    "\u{110}\u{143}\u{D2}\u{D3}\u{D4}\u{150}\u{D6}\u{15A}\u{170}\u{D9}\u{DA}\u{DB}\u{DC}\u{118}\u{21A}\u{DF}",
    "\u{E0}\u{E1}\u{E2}\u{103}\u{E4}\u{107}\u{E6}\u{E7}\u{E8}\u{E9}\u{EA}\u{EB}\u{EC}\u{ED}\u{EE}\u{EF}",
    "\u{111}\u{144}\u{F2}\u{F3}\u{F4}\u{151}\u{F6}\u{15B}\u{171}\u{F9}\u{FA}\u{FB}\u{FC}\u{119}\u{21B}\u{FF}",
));

/// `JIS_X0201`.
#[rustfmt::skip]
const JIS_X0201: Table = Table(concat!(
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{FF61}\u{FF62}\u{FF63}\u{FF64}\u{FF65}\u{FF66}\u{FF67}\u{FF68}\u{FF69}\u{FF6A}\u{FF6B}\u{FF6C}\u{FF6D}\u{FF6E}\u{FF6F}",
    "\u{FF70}\u{FF71}\u{FF72}\u{FF73}\u{FF74}\u{FF75}\u{FF76}\u{FF77}\u{FF78}\u{FF79}\u{FF7A}\u{FF7B}\u{FF7C}\u{FF7D}\u{FF7E}\u{FF7F}",
    "\u{FF80}\u{FF81}\u{FF82}\u{FF83}\u{FF84}\u{FF85}\u{FF86}\u{FF87}\u{FF88}\u{FF89}\u{FF8A}\u{FF8B}\u{FF8C}\u{FF8D}\u{FF8E}\u{FF8F}",
    "\u{FF90}\u{FF91}\u{FF92}\u{FF93}\u{FF94}\u{FF95}\u{FF96}\u{FF97}\u{FF98}\u{FF99}\u{FF9A}\u{FF9B}\u{FF9C}\u{FF9D}\u{FF9E}\u{FF9F}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
));

/// `KOI8-U`.
#[rustfmt::skip]
const KOI8_U: Table = Table(concat!(
    "\u{2500}\u{2502}\u{250C}\u{2510}\u{2514}\u{2518}\u{251C}\u{2524}\u{252C}\u{2534}\u{253C}\u{2580}\u{2584}\u{2588}\u{258C}\u{2590}",
    "\u{2591}\u{2592}\u{2593}\u{2320}\u{25A0}\u{2219}\u{221A}\u{2248}\u{2264}\u{2265}\u{A0}\u{2321}\u{B0}\u{B2}\u{B7}\u{F7}",
    "\u{2550}\u{2551}\u{2552}\u{451}\u{454}\u{2554}\u{456}\u{457}\u{2557}\u{2558}\u{2559}\u{255A}\u{255B}\u{491}\u{255D}\u{255E}",
    "\u{255F}\u{2560}\u{2561}\u{401}\u{404}\u{2563}\u{406}\u{407}\u{2566}\u{2567}\u{2568}\u{2569}\u{256A}\u{490}\u{256C}\u{A9}",
    "\u{44E}\u{430}\u{431}\u{446}\u{434}\u{435}\u{444}\u{433}\u{445}\u{438}\u{439}\u{43A}\u{43B}\u{43C}\u{43D}\u{43E}",
    "\u{43F}\u{44F}\u{440}\u{441}\u{442}\u{443}\u{436}\u{432}\u{44C}\u{44B}\u{437}\u{448}\u{44D}\u{449}\u{447}\u{44A}",
    "\u{42E}\u{410}\u{411}\u{426}\u{414}\u{415}\u{424}\u{413}\u{425}\u{418}\u{419}\u{41A}\u{41B}\u{41C}\u{41D}\u{41E}",
    "\u{41F}\u{42F}\u{420}\u{421}\u{422}\u{423}\u{416}\u{412}\u{42C}\u{42B}\u{417}\u{428}\u{42D}\u{429}\u{427}\u{42A}",
));

/// `x-IBM1006`.
#[rustfmt::skip]
const X_IBM1006: Table = Table(concat!(
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}",
    "\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}",
    "\u{A0}\u{6F0}\u{6F1}\u{6F2}\u{6F3}\u{6F4}\u{6F5}\u{6F6}\u{6F7}\u{6F8}\u{6F9}\u{60C}\u{61B}\u{AD}\u{61F}\u{FE81}",
    "\u{FE8D}\u{FE8E}\u{F8FB}\u{FE8F}\u{FE91}\u{FB56}\u{FB58}\u{FE93}\u{FE95}\u{FE97}\u{FB66}\u{FB68}\u{FE99}\u{FE9B}\u{FE9D}\u{FE9F}",
    "\u{FB7A}\u{FB7C}\u{FEA1}\u{FEA3}\u{FEA5}\u{FEA7}\u{FEA9}\u{FB88}\u{FEAB}\u{FEAD}\u{FB8C}\u{FEAF}\u{FB8A}\u{FEB1}\u{FEB3}\u{FEB5}",
    "\u{FEB7}\u{FEB9}\u{FEBB}\u{FEBD}\u{FEBF}\u{FEC3}\u{FEC7}\u{FEC9}\u{FECA}\u{FECB}\u{FECC}\u{FECD}\u{FECE}\u{FECF}\u{FED0}\u{FED1}",
    "\u{FED3}\u{FED5}\u{FED7}\u{FB8E}\u{FEDB}\u{FB92}\u{FB94}\u{FEDD}\u{FEDF}\u{FEE0}\u{FEE1}\u{FEE3}\u{FB9E}\u{FEE5}\u{FEE7}\u{FE85}",
    "\u{FEED}\u{FBA6}\u{FBA8}\u{FBA9}\u{FBAA}\u{FE80}\u{FE89}\u{FE8A}\u{FE8B}\u{FBFC}\u{FBFD}\u{FBFE}\u{FBB0}\u{FBAE}\u{FE7C}\u{FE7D}",
));

/// `x-IBM1025`.
#[rustfmt::skip]
const X_IBM1025: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{A}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{A0}\u{452}\u{453}\u{451}\u{454}\u{455}\u{456}\u{457}\u{458}[.<(+!",
    "&\u{459}\u{45A}\u{45B}\u{45C}\u{45E}\u{45F}\u{42A}\u{2116}\u{402}]$*);^",
    "-/\u{403}\u{401}\u{404}\u{405}\u{406}\u{407}\u{408}\u{409}|,%_>?",
    "\u{40A}\u{40B}\u{40C}\u{AD}\u{40E}\u{40F}\u{44E}\u{430}\u{431}`:#@'=\u{22}",
    "\u{446}abcdefghi\u{434}\u{435}\u{444}\u{433}\u{445}\u{438}",
    "\u{439}jklmnopqr\u{43A}\u{43B}\u{43C}\u{43D}\u{43E}\u{43F}",
    "\u{44F}~stuvwxyz\u{440}\u{441}\u{442}\u{443}\u{436}\u{432}",
    "\u{44C}\u{44B}\u{437}\u{448}\u{44D}\u{449}\u{447}\u{44A}\u{42E}\u{410}\u{411}\u{426}\u{414}\u{415}\u{424}\u{413}",
    "{ABCDEFGHI\u{425}\u{418}\u{419}\u{41A}\u{41B}\u{41C}",
    "}JKLMNOPQR\u{41D}\u{41E}\u{41F}\u{42F}\u{420}\u{421}",
    "\u{5C}\u{A7}STUVWXYZ\u{422}\u{423}\u{416}\u{412}\u{42C}\u{42B}",
    "0123456789\u{417}\u{428}\u{42D}\u{429}\u{427}\u{9F}",
));

/// `x-IBM1046`.
#[rustfmt::skip]
const X_IBM1046: Table = Table(concat!(
    "\u{FE88}\u{D7}\u{F7}\u{F8F6}\u{F8F5}\u{F8F4}\u{F8F7}\u{FE71}\u{88}\u{25A0}\u{2502}\u{2500}\u{2510}\u{250C}\u{2514}\u{2518}",
    "\u{FE79}\u{FE7B}\u{FE7D}\u{FE7F}\u{FE77}\u{FE8A}\u{FEF0}\u{FEF3}\u{FEF2}\u{FECE}\u{FECF}\u{FED0}\u{FEF6}\u{FEF8}\u{FEFA}\u{FEFC}",
    "\u{A0}\u{F8FA}\u{F8F9}\u{F8F8}\u{A4}\u{F8FB}\u{FE8B}\u{FE91}\u{FE97}\u{FE9B}\u{FE9F}\u{FEA3}\u{60C}\u{AD}\u{FEA7}\u{FEB3}",
    "\u{660}\u{661}\u{662}\u{663}\u{664}\u{665}\u{666}\u{667}\u{668}\u{669}\u{FEB7}\u{61B}\u{FEBB}\u{FEBF}\u{FECA}\u{61F}",
    "\u{FECB}\u{FE80}\u{FE81}\u{FE83}\u{FE85}\u{FE87}\u{FE89}\u{FE8D}\u{FE8F}\u{FE93}\u{FE95}\u{FE99}\u{FE9D}\u{FEA1}\u{FEA5}\u{FEA9}",
    "\u{FEAB}\u{FEAD}\u{FEAF}\u{FEB1}\u{FEB5}\u{FEB9}\u{FEBD}\u{FEC3}\u{FEC7}\u{FEC9}\u{FECD}\u{FECC}\u{FE82}\u{FE84}\u{FE8E}\u{FED3}",
    "\u{640}\u{FED1}\u{FED5}\u{FED9}\u{FEDD}\u{FEE1}\u{FEE5}\u{FEEB}\u{FEED}\u{FEEF}\u{FEF1}\u{FE70}\u{FE72}\u{FE74}\u{FE76}\u{FE78}",
    "\u{FE7A}\u{FE7C}\u{FE7E}\u{FED7}\u{FEDB}\u{FEDF}\u{F8FC}\u{FEF5}\u{FEF7}\u{FEF9}\u{FEFB}\u{FEE3}\u{FEE7}\u{FEEC}\u{FEE9}\u{FFFD}",
));

/// `x-IBM1097`.
#[rustfmt::skip]
const X_IBM1097: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{85}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{A0}\u{60C}\u{64B}\u{FE81}\u{FE82}\u{F8FA}\u{FE8D}\u{FE8E}\u{F8FB}\u{A4}.<(+|",
    "&\u{FE80}\u{FE83}\u{FE84}\u{F8F9}\u{FE85}\u{FE8B}\u{FE8F}\u{FE91}\u{FB56}!$*);\u{AC}",
    "-/\u{FB58}\u{FE95}\u{FE97}\u{FE99}\u{FE9B}\u{FE9D}\u{FE9F}\u{FB7A}\u{61B},%_>?",
    "\u{FB7C}\u{FEA1}\u{FEA3}\u{FEA5}\u{FEA7}\u{FEA9}\u{FEAB}\u{FEAD}\u{FEAF}`:#@'=\u{22}",
    "\u{FB8A}abcdefghi\u{AB}\u{BB}\u{FEB1}\u{FEB3}\u{FEB5}\u{FEB7}",
    "\u{FEB9}jklmnopqr\u{FEBB}\u{FEBD}\u{FEBF}\u{FEC1}\u{FEC3}\u{FEC5}",
    "\u{FEC7}~stuvwxyz\u{FEC9}\u{FECA}\u{FECB}\u{FECC}\u{FECD}\u{FECE}",
    "\u{FECF}\u{FED0}\u{FED1}\u{FED3}\u{FED5}\u{FED7}\u{FB8E}\u{FEDB}\u{FB92}\u{FB94}[]\u{FEDD}\u{FEDF}\u{FEE1}\u{D7}",
    "{ABCDEFGHI\u{AD}\u{FEE3}\u{FEE5}\u{FEE7}\u{FEED}\u{FEE9}",
    "}JKLMNOPQR\u{FEEB}\u{FEEC}\u{FBA4}\u{FBFC}\u{FBFD}\u{FBFE}",
    "\u{5C}\u{61F}STUVWXYZ\u{640}\u{6F0}\u{6F1}\u{6F2}\u{6F3}\u{6F4}",
    "0123456789\u{6F5}\u{6F6}\u{6F7}\u{6F8}\u{6F9}\u{9F}",
));

/// `x-IBM1098`.
#[rustfmt::skip]
const X_IBM1098: Table = Table(concat!(
    "\u{FFFD}\u{FFFD}\u{60C}\u{61B}\u{61F}\u{64B}\u{FE81}\u{FE82}\u{F8FA}\u{FE8D}\u{FE8E}\u{F8FB}\u{FE80}\u{FE83}\u{FE84}\u{F8F9}",
    "\u{FE85}\u{FE8B}\u{FE8F}\u{FE91}\u{FB56}\u{FB58}\u{FE95}\u{FE97}\u{FE99}\u{FE9B}\u{FE9D}\u{FE9F}\u{FB7A}\u{FB7C}\u{D7}\u{FEA1}",
    "\u{FEA3}\u{FEA5}\u{FEA7}\u{FEA9}\u{FEAB}\u{FEAD}\u{FEAF}\u{FB8A}\u{FEB1}\u{FEB3}\u{FEB5}\u{FEB7}\u{FEB9}\u{FEBB}\u{AB}\u{BB}",
    "\u{2591}\u{2592}\u{2593}\u{2502}\u{2524}\u{FEBD}\u{FEBF}\u{FEC1}\u{FEC3}\u{2563}\u{2551}\u{2557}\u{255D}\u{A4}\u{FEC5}\u{2510}",
    "\u{2514}\u{2534}\u{252C}\u{251C}\u{2500}\u{253C}\u{FEC7}\u{FEC9}\u{255A}\u{2554}\u{2569}\u{2566}\u{2560}\u{2550}\u{256C}\u{FFFD}",
    "\u{FECA}\u{FECB}\u{FECC}\u{FECD}\u{FECE}\u{FECF}\u{FED0}\u{FED1}\u{FED3}\u{2518}\u{250C}\u{2588}\u{2584}\u{FED5}\u{FED7}\u{2580}",
    "\u{FB8E}\u{FEDB}\u{FB92}\u{FB94}\u{FEDD}\u{FEDF}\u{FEE1}\u{FEE3}\u{FEE5}\u{FEE7}\u{FEED}\u{FEE9}\u{FEEB}\u{FEEC}\u{FBA4}\u{FBFC}",
    "\u{AD}\u{FBFD}\u{FBFE}\u{640}\u{6F0}\u{6F1}\u{6F2}\u{6F3}\u{6F4}\u{6F5}\u{6F6}\u{6F7}\u{6F8}\u{6F9}\u{25A0}\u{A0}",
));

/// `x-IBM1112`.
#[rustfmt::skip]
const X_IBM1112: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{A}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{A0}\u{161}\u{E4}\u{105}\u{12F}\u{16B}\u{E5}\u{113}\u{17E}\u{A2}.<(+|",
    "&\u{E9}\u{119}\u{117}\u{10D}\u{173}\u{201E}\u{201C}\u{123}\u{DF}!$*);\u{AC}",
    "-/\u{160}\u{C4}\u{104}\u{12E}\u{16A}\u{C5}\u{112}\u{17D}\u{A6},%_>?",
    "\u{F8}\u{C9}\u{118}\u{116}\u{10C}\u{172}\u{12A}\u{13B}\u{122}`:#@'=\u{22}",
    "\u{D8}abcdefghi\u{AB}\u{BB}\u{101}\u{17C}\u{144}\u{B1}",
    "\u{B0}jklmnopqr\u{156}\u{157}\u{E6}\u{137}\u{C6}\u{A4}",
    "\u{B5}~stuvwxyz\u{201D}\u{17A}\u{100}\u{17B}\u{143}\u{AE}",
    "^\u{A3}\u{12B}\u{B7}\u{A9}\u{A7}\u{B6}\u{BC}\u{BD}\u{BE}[]\u{179}\u{136}\u{13C}\u{D7}",
    "{ABCDEFGHI\u{AD}\u{14D}\u{F6}\u{146}\u{F3}\u{F5}",
    "}JKLMNOPQR\u{B9}\u{107}\u{FC}\u{142}\u{15B}\u{2019}",
    "\u{5C}\u{F7}STUVWXYZ\u{B2}\u{14C}\u{D6}\u{145}\u{D3}\u{D5}",
    "0123456789\u{B3}\u{106}\u{DC}\u{141}\u{15A}\u{9F}",
));

/// `x-IBM1122`.
#[rustfmt::skip]
const X_IBM1122: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{A}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{A0}\u{E2}{\u{E0}\u{E1}\u{E3}}\u{E7}\u{F1}\u{A7}.<(+!",
    "&`\u{EA}\u{EB}\u{E8}\u{ED}\u{EE}\u{EF}\u{EC}\u{DF}\u{A4}\u{C5}*);^",
    "-/\u{C2}#\u{C0}\u{C1}\u{C3}$\u{C7}\u{D1}\u{F6},%_>?",
    "\u{F8}\u{5C}\u{CA}\u{CB}\u{C8}\u{CD}\u{CE}\u{CF}\u{CC}\u{E9}:\u{C4}\u{D6}'=\u{22}",
    "\u{D8}abcdefghi\u{AB}\u{BB}\u{161}\u{FD}\u{17E}\u{B1}",
    "\u{B0}jklmnopqr\u{AA}\u{BA}\u{E6}\u{B8}\u{C6}]",
    "\u{B5}\u{FC}stuvwxyz\u{A1}\u{BF}\u{160}\u{DD}\u{17D}\u{AE}",
    "\u{A2}\u{A3}\u{A5}\u{B7}\u{A9}[\u{B6}\u{BC}\u{BD}\u{BE}\u{AC}|\u{203E}\u{A8}\u{B4}\u{D7}",
    "\u{E4}ABCDEFGHI\u{AD}\u{F4}\u{A6}\u{F2}\u{F3}\u{F5}",
    "\u{E5}JKLMNOPQR\u{B9}\u{FB}~\u{F9}\u{FA}\u{FF}",
    "\u{C9}\u{F7}STUVWXYZ\u{B2}\u{D4}@\u{D2}\u{D3}\u{D5}",
    "0123456789\u{B3}\u{DB}\u{DC}\u{D9}\u{DA}\u{9F}",
));

/// `x-IBM1123`.
#[rustfmt::skip]
const X_IBM1123: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{A}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{A0}\u{452}\u{491}\u{451}\u{454}\u{455}\u{456}\u{457}\u{458}[.<(+!",
    "&\u{459}\u{45A}\u{45B}\u{45C}\u{45E}\u{45F}\u{42A}\u{2116}\u{402}]$*);^",
    "-/\u{490}\u{401}\u{404}\u{405}\u{406}\u{407}\u{408}\u{409}|,%_>?",
    "\u{40A}\u{40B}\u{40C}\u{AD}\u{40E}\u{40F}\u{44E}\u{430}\u{431}`:#@'=\u{22}",
    "\u{446}abcdefghi\u{434}\u{435}\u{444}\u{433}\u{445}\u{438}",
    "\u{439}jklmnopqr\u{43A}\u{43B}\u{43C}\u{43D}\u{43E}\u{43F}",
    "\u{44F}~stuvwxyz\u{440}\u{441}\u{442}\u{443}\u{436}\u{432}",
    "\u{44C}\u{44B}\u{437}\u{448}\u{44D}\u{449}\u{447}\u{44A}\u{42E}\u{410}\u{411}\u{426}\u{414}\u{415}\u{424}\u{413}",
    "{ABCDEFGHI\u{425}\u{418}\u{419}\u{41A}\u{41B}\u{41C}",
    "}JKLMNOPQR\u{41D}\u{41E}\u{41F}\u{42F}\u{420}\u{421}",
    "\u{5C}\u{A7}STUVWXYZ\u{422}\u{423}\u{416}\u{412}\u{42C}\u{42B}",
    "0123456789\u{417}\u{428}\u{42D}\u{429}\u{427}\u{9F}",
));

/// `x-IBM1124`.
#[rustfmt::skip]
const X_IBM1124: Table = Table(concat!(
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}",
    "\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}",
    "\u{A0}\u{401}\u{402}\u{490}\u{404}\u{405}\u{406}\u{407}\u{408}\u{409}\u{40A}\u{40B}\u{40C}\u{AD}\u{40E}\u{40F}",
    "\u{410}\u{411}\u{412}\u{413}\u{414}\u{415}\u{416}\u{417}\u{418}\u{419}\u{41A}\u{41B}\u{41C}\u{41D}\u{41E}\u{41F}",
    "\u{420}\u{421}\u{422}\u{423}\u{424}\u{425}\u{426}\u{427}\u{428}\u{429}\u{42A}\u{42B}\u{42C}\u{42D}\u{42E}\u{42F}",
    "\u{430}\u{431}\u{432}\u{433}\u{434}\u{435}\u{436}\u{437}\u{438}\u{439}\u{43A}\u{43B}\u{43C}\u{43D}\u{43E}\u{43F}",
    "\u{440}\u{441}\u{442}\u{443}\u{444}\u{445}\u{446}\u{447}\u{448}\u{449}\u{44A}\u{44B}\u{44C}\u{44D}\u{44E}\u{44F}",
    "\u{2116}\u{451}\u{452}\u{491}\u{454}\u{455}\u{456}\u{457}\u{458}\u{459}\u{45A}\u{45B}\u{45C}\u{A7}\u{45E}\u{45F}",
));

/// `x-IBM1129`.
#[rustfmt::skip]
const X_IBM1129: Table = Table(concat!(
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}",
    "\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}",
    "\u{A0}\u{A1}\u{A2}\u{A3}\u{A4}\u{A5}\u{A6}\u{A7}\u{153}\u{A9}\u{AA}\u{AB}\u{AC}\u{AD}\u{AE}\u{AF}",
    "\u{B0}\u{B1}\u{B2}\u{B3}\u{178}\u{B5}\u{B6}\u{B7}\u{152}\u{B9}\u{BA}\u{BB}\u{BC}\u{BD}\u{BE}\u{BF}",
    "\u{C0}\u{C1}\u{C2}\u{102}\u{C4}\u{C5}\u{C6}\u{C7}\u{C8}\u{C9}\u{CA}\u{CB}\u{300}\u{CD}\u{CE}\u{CF}",
    "\u{110}\u{D1}\u{309}\u{D3}\u{D4}\u{1A0}\u{D6}\u{D7}\u{D8}\u{D9}\u{DA}\u{DB}\u{DC}\u{1AF}\u{303}\u{DF}",
    "\u{E0}\u{E1}\u{E2}\u{103}\u{E4}\u{E5}\u{E6}\u{E7}\u{E8}\u{E9}\u{EA}\u{EB}\u{301}\u{ED}\u{EE}\u{EF}",
    "\u{111}\u{F1}\u{323}\u{F3}\u{F4}\u{1A1}\u{F6}\u{F7}\u{F8}\u{F9}\u{FA}\u{FB}\u{FC}\u{1B0}\u{20AB}\u{FF}",
));

/// `x-IBM1166`.
#[rustfmt::skip]
const X_IBM1166: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{A}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{A0}\u{4D9}\u{493}\u{451}\u{454}\u{455}\u{456}\u{49B}\u{458}[.<(+!",
    "&\u{4A3}\u{4E9}\u{4B1}\u{4AF}\u{45E}\u{4BB}\u{42A}\u{2116}\u{4D8}]$*);^",
    "-/\u{492}\u{401}\u{404}\u{405}\u{406}\u{49A}\u{408}\u{4A2}|,%_>?",
    "\u{4E8}\u{4B0}\u{4AE}\u{AD}\u{40E}\u{4BA}\u{44E}\u{430}\u{431}`:#@'=\u{22}",
    "\u{446}abcdefghi\u{434}\u{435}\u{444}\u{433}\u{445}\u{438}",
    "\u{439}jklmnopqr\u{43A}\u{43B}\u{43C}\u{43D}\u{43E}\u{43F}",
    "\u{44F}~stuvwxyz\u{440}\u{441}\u{442}\u{443}\u{436}\u{432}",
    "\u{44C}\u{44B}\u{437}\u{448}\u{44D}\u{449}\u{447}\u{44A}\u{42E}\u{410}\u{411}\u{426}\u{414}\u{415}\u{424}\u{413}",
    "{ABCDEFGHI\u{425}\u{418}\u{419}\u{41A}\u{41B}\u{41C}",
    "}JKLMNOPQR\u{41D}\u{41E}\u{41F}\u{42F}\u{420}\u{421}",
    "\u{5C}\u{20AC}STUVWXYZ\u{422}\u{423}\u{416}\u{412}\u{42C}\u{42B}",
    "0123456789\u{417}\u{428}\u{42D}\u{429}\u{427}\u{9F}",
));

/// `x-IBM737`.
#[rustfmt::skip]
const X_IBM737: Table = Table(concat!(
    "\u{391}\u{392}\u{393}\u{394}\u{395}\u{396}\u{397}\u{398}\u{399}\u{39A}\u{39B}\u{39C}\u{39D}\u{39E}\u{39F}\u{3A0}",
    "\u{3A1}\u{3A3}\u{3A4}\u{3A5}\u{3A6}\u{3A7}\u{3A8}\u{3A9}\u{3B1}\u{3B2}\u{3B3}\u{3B4}\u{3B5}\u{3B6}\u{3B7}\u{3B8}",
    "\u{3B9}\u{3BA}\u{3BB}\u{3BC}\u{3BD}\u{3BE}\u{3BF}\u{3C0}\u{3C1}\u{3C3}\u{3C2}\u{3C4}\u{3C5}\u{3C6}\u{3C7}\u{3C8}",
    "\u{2591}\u{2592}\u{2593}\u{2502}\u{2524}\u{2561}\u{2562}\u{2556}\u{2555}\u{2563}\u{2551}\u{2557}\u{255D}\u{255C}\u{255B}\u{2510}",
    "\u{2514}\u{2534}\u{252C}\u{251C}\u{2500}\u{253C}\u{255E}\u{255F}\u{255A}\u{2554}\u{2569}\u{2566}\u{2560}\u{2550}\u{256C}\u{2567}",
    "\u{2568}\u{2564}\u{2565}\u{2559}\u{2558}\u{2552}\u{2553}\u{256B}\u{256A}\u{2518}\u{250C}\u{2588}\u{2584}\u{258C}\u{2590}\u{2580}",
    "\u{3C9}\u{3AC}\u{3AD}\u{3AE}\u{3CA}\u{3AF}\u{3CC}\u{3CD}\u{3CB}\u{3CE}\u{386}\u{388}\u{389}\u{38A}\u{38C}\u{38E}",
    "\u{38F}\u{B1}\u{2265}\u{2264}\u{3AA}\u{3AB}\u{F7}\u{2248}\u{B0}\u{2219}\u{B7}\u{221A}\u{207F}\u{B2}\u{25A0}\u{A0}",
));

/// `x-IBM833`.
#[rustfmt::skip]
const X_IBM833: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{85}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{FFFD}\u{FFA0}\u{FFA1}\u{FFA2}\u{FFA3}\u{FFA4}\u{FFA5}\u{FFA6}\u{FFA7}\u{A2}.<(+|",
    "&\u{FFFD}\u{FFA8}\u{FFA9}\u{FFAA}\u{FFAB}\u{FFAC}\u{FFAD}\u{FFAE}\u{FFAF}!$*);\u{AC}",
    "-/\u{FFB0}\u{FFB1}\u{FFB2}\u{FFB3}\u{FFB4}\u{FFB5}\u{FFB6}\u{FFB7}\u{A6},%_>?",
    "[\u{FFFD}\u{FFB8}\u{FFB9}\u{FFBA}\u{FFBB}\u{FFBC}\u{FFBD}\u{FFBE}`:#@'=\u{22}",
    "]abcdefghi\u{FFC2}\u{FFC3}\u{FFC4}\u{FFC5}\u{FFC6}\u{FFC7}",
    "\u{FFFD}jklmnopqr\u{FFCA}\u{FFCB}\u{FFCC}\u{FFCD}\u{FFCE}\u{FFCF}",
    "\u{203E}~stuvwxyz\u{FFD2}\u{FFD3}\u{FFD4}\u{FFD5}\u{FFD6}\u{FFD7}",
    "^\u{FFFD}\u{5C}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFDA}\u{FFDB}\u{FFDC}\u{FFFD}\u{FFFD}\u{FFFD}",
    "{ABCDEFGHI\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "}JKLMNOPQR\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{20A9}\u{FFFD}STUVWXYZ\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "0123456789\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{9F}",
));

/// `x-IBM856`.
#[rustfmt::skip]
const X_IBM856: Table = Table(concat!(
    "\u{5D0}\u{5D1}\u{5D2}\u{5D3}\u{5D4}\u{5D5}\u{5D6}\u{5D7}\u{5D8}\u{5D9}\u{5DA}\u{5DB}\u{5DC}\u{5DD}\u{5DE}\u{5DF}",
    "\u{5E0}\u{5E1}\u{5E2}\u{5E3}\u{5E4}\u{5E5}\u{5E6}\u{5E7}\u{5E8}\u{5E9}\u{5EA}\u{FFFD}\u{A3}\u{FFFD}\u{D7}\u{FFFD}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{AE}\u{AC}\u{BD}\u{BC}\u{FFFD}\u{AB}\u{BB}",
    "\u{2591}\u{2592}\u{2593}\u{2502}\u{2524}\u{FFFD}\u{FFFD}\u{FFFD}\u{A9}\u{2563}\u{2551}\u{2557}\u{255D}\u{A2}\u{A5}\u{2510}",
    "\u{2514}\u{2534}\u{252C}\u{251C}\u{2500}\u{253C}\u{FFFD}\u{FFFD}\u{255A}\u{2554}\u{2569}\u{2566}\u{2560}\u{2550}\u{256C}\u{A4}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{2518}\u{250C}\u{2588}\u{2584}\u{A6}\u{FFFD}\u{2580}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{B5}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{203E}\u{B4}",
    "\u{AD}\u{B1}\u{2017}\u{BE}\u{B6}\u{A7}\u{F7}\u{B8}\u{B0}\u{A8}\u{2022}\u{B9}\u{B3}\u{B2}\u{25A0}\u{A0}",
));

/// `x-IBM874`.
#[rustfmt::skip]
const X_IBM874: Table = Table(concat!(
    "\u{20AC}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{E48}\u{E01}\u{E02}\u{E03}\u{E04}\u{E05}\u{E06}\u{E07}\u{E08}\u{E09}\u{E0A}\u{E0B}\u{E0C}\u{E0D}\u{E0E}\u{E0F}",
    "\u{E10}\u{E11}\u{E12}\u{E13}\u{E14}\u{E15}\u{E16}\u{E17}\u{E18}\u{E19}\u{E1A}\u{E1B}\u{E1C}\u{E1D}\u{E1E}\u{E1F}",
    "\u{E20}\u{E21}\u{E22}\u{E23}\u{E24}\u{E25}\u{E26}\u{E27}\u{E28}\u{E29}\u{E2A}\u{E2B}\u{E2C}\u{E2D}\u{E2E}\u{E2F}",
    "\u{E30}\u{E31}\u{E32}\u{E33}\u{E34}\u{E35}\u{E36}\u{E37}\u{E38}\u{E39}\u{E3A}\u{E49}\u{E4A}\u{E4B}\u{E4C}\u{E3F}",
    "\u{E40}\u{E41}\u{E42}\u{E43}\u{E44}\u{E45}\u{E46}\u{E47}\u{E48}\u{E49}\u{E4A}\u{E4B}\u{E4C}\u{E4D}\u{E4E}\u{E4F}",
    "\u{E50}\u{E51}\u{E52}\u{E53}\u{E54}\u{E55}\u{E56}\u{E57}\u{E58}\u{E59}\u{E5A}\u{E5B}\u{A2}\u{AC}\u{A6}\u{A0}",
));

/// `x-IBM875`.
#[rustfmt::skip]
const X_IBM875: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{9C}\u{9}\u{86}\u{7F}\u{97}\u{8D}\u{8E}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{9D}\u{A}\u{8}\u{87}\u{18}\u{19}\u{92}\u{8F}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{A}\u{17}\u{1B}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{5}\u{6}\u{7}",
    "\u{90}\u{91}\u{16}\u{93}\u{94}\u{95}\u{96}\u{4}\u{98}\u{99}\u{9A}\u{9B}\u{14}\u{15}\u{9E}\u{1A}",
    "\u{20}\u{391}\u{392}\u{393}\u{394}\u{395}\u{396}\u{397}\u{398}\u{399}[.<(+!",
    "&\u{39A}\u{39B}\u{39C}\u{39D}\u{39E}\u{39F}\u{3A0}\u{3A1}\u{3A3}]$*);^",
    "-/\u{3A4}\u{3A5}\u{3A6}\u{3A7}\u{3A8}\u{3A9}\u{3AA}\u{3AB}|,%_>?",
    "\u{A8}\u{386}\u{388}\u{389}\u{A0}\u{38A}\u{38C}\u{38E}\u{38F}`:#@'=\u{22}",
    "\u{385}abcdefghi\u{3B1}\u{3B2}\u{3B3}\u{3B4}\u{3B5}\u{3B6}",
    "\u{B0}jklmnopqr\u{3B7}\u{3B8}\u{3B9}\u{3BA}\u{3BB}\u{3BC}",
    "\u{B4}~stuvwxyz\u{3BD}\u{3BE}\u{3BF}\u{3C0}\u{3C1}\u{3C3}",
    "\u{A3}\u{3AC}\u{3AD}\u{3AE}\u{3CA}\u{3AF}\u{3CC}\u{3CD}\u{3CB}\u{3CE}\u{3C2}\u{3C4}\u{3C5}\u{3C6}\u{3C7}\u{3C8}",
    "{ABCDEFGHI\u{AD}\u{3C9}\u{390}\u{3B0}\u{2018}\u{2015}",
    "}JKLMNOPQR\u{B1}\u{BD}\u{FFFD}\u{387}\u{2019}\u{A6}",
    "\u{5C}\u{FFFD}STUVWXYZ\u{B2}\u{A7}\u{FFFD}\u{FFFD}\u{AB}\u{AC}",
    "0123456789\u{B3}\u{A9}\u{FFFD}\u{FFFD}\u{BB}\u{9F}",
));

/// `x-IBM921`.
#[rustfmt::skip]
const X_IBM921: Table = Table(concat!(
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}",
    "\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}",
    "\u{A0}\u{201D}\u{A2}\u{A3}\u{A4}\u{201E}\u{A6}\u{A7}\u{D8}\u{A9}\u{156}\u{AB}\u{AC}\u{AD}\u{AE}\u{C6}",
    "\u{B0}\u{B1}\u{B2}\u{B3}\u{201C}\u{B5}\u{B6}\u{B7}\u{F8}\u{B9}\u{157}\u{BB}\u{BC}\u{BD}\u{BE}\u{E6}",
    "\u{104}\u{12E}\u{100}\u{106}\u{C4}\u{C5}\u{118}\u{112}\u{10C}\u{C9}\u{179}\u{116}\u{122}\u{136}\u{12A}\u{13B}",
    "\u{160}\u{143}\u{145}\u{D3}\u{14C}\u{D5}\u{D6}\u{D7}\u{172}\u{141}\u{15A}\u{16A}\u{DC}\u{17B}\u{17D}\u{DF}",
    "\u{105}\u{12F}\u{101}\u{107}\u{E4}\u{E5}\u{119}\u{113}\u{10D}\u{E9}\u{17A}\u{117}\u{123}\u{137}\u{12B}\u{13C}",
    "\u{161}\u{144}\u{146}\u{F3}\u{14D}\u{F5}\u{F6}\u{F7}\u{173}\u{142}\u{15B}\u{16B}\u{FC}\u{17C}\u{17E}\u{2019}",
));

/// `x-IBM922`.
#[rustfmt::skip]
const X_IBM922: Table = Table(concat!(
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}",
    "\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}",
    "\u{A0}\u{A1}\u{A2}\u{A3}\u{A4}\u{A5}\u{A6}\u{A7}\u{A8}\u{A9}\u{AA}\u{AB}\u{AC}\u{AD}\u{AE}\u{203E}",
    "\u{B0}\u{B1}\u{B2}\u{B3}\u{B4}\u{B5}\u{B6}\u{B7}\u{B8}\u{B9}\u{BA}\u{BB}\u{BC}\u{BD}\u{BE}\u{BF}",
    "\u{C0}\u{C1}\u{C2}\u{C3}\u{C4}\u{C5}\u{C6}\u{C7}\u{C8}\u{C9}\u{CA}\u{CB}\u{CC}\u{CD}\u{CE}\u{CF}",
    "\u{160}\u{D1}\u{D2}\u{D3}\u{D4}\u{D5}\u{D6}\u{D7}\u{D8}\u{D9}\u{DA}\u{DB}\u{DC}\u{DD}\u{17D}\u{DF}",
    "\u{E0}\u{E1}\u{E2}\u{E3}\u{E4}\u{E5}\u{E6}\u{E7}\u{E8}\u{E9}\u{EA}\u{EB}\u{EC}\u{ED}\u{EE}\u{EF}",
    "\u{161}\u{F1}\u{F2}\u{F3}\u{F4}\u{F5}\u{F6}\u{F7}\u{F8}\u{F9}\u{FA}\u{FB}\u{FC}\u{FD}\u{17E}\u{FF}",
));

/// `x-iso-8859-11`.
#[rustfmt::skip]
const X_ISO_8859_11: Table = Table(concat!(
    "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}",
    "\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}",
    "\u{A0}\u{E01}\u{E02}\u{E03}\u{E04}\u{E05}\u{E06}\u{E07}\u{E08}\u{E09}\u{E0A}\u{E0B}\u{E0C}\u{E0D}\u{E0E}\u{E0F}",
    "\u{E10}\u{E11}\u{E12}\u{E13}\u{E14}\u{E15}\u{E16}\u{E17}\u{E18}\u{E19}\u{E1A}\u{E1B}\u{E1C}\u{E1D}\u{E1E}\u{E1F}",
    "\u{E20}\u{E21}\u{E22}\u{E23}\u{E24}\u{E25}\u{E26}\u{E27}\u{E28}\u{E29}\u{E2A}\u{E2B}\u{E2C}\u{E2D}\u{E2E}\u{E2F}",
    "\u{E30}\u{E31}\u{E32}\u{E33}\u{E34}\u{E35}\u{E36}\u{E37}\u{E38}\u{E39}\u{E3A}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{E3F}",
    "\u{E40}\u{E41}\u{E42}\u{E43}\u{E44}\u{E45}\u{E46}\u{E47}\u{E48}\u{E49}\u{E4A}\u{E4B}\u{E4C}\u{E4D}\u{E4E}\u{E4F}",
    "\u{E50}\u{E51}\u{E52}\u{E53}\u{E54}\u{E55}\u{E56}\u{E57}\u{E58}\u{E59}\u{E5A}\u{E5B}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
));

/// `x-MacArabic`.
#[rustfmt::skip]
const X_MACARABIC: Table = Table(concat!(
    "\u{C4}\u{A0}\u{C7}\u{C9}\u{D1}\u{D6}\u{DC}\u{E1}\u{E0}\u{E2}\u{E4}\u{6BA}\u{AB}\u{E7}\u{E9}\u{E8}",
    "\u{EA}\u{EB}\u{ED}\u{2026}\u{EE}\u{EF}\u{F1}\u{F3}\u{BB}\u{F4}\u{F6}\u{F7}\u{FA}\u{F9}\u{FB}\u{FC}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{66A}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{60C}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{660}\u{661}\u{662}\u{663}\u{664}\u{665}\u{666}\u{667}\u{668}\u{669}\u{FFFD}\u{61B}\u{FFFD}\u{FFFD}\u{FFFD}\u{61F}",
    "\u{66D}\u{621}\u{622}\u{623}\u{624}\u{625}\u{626}\u{627}\u{628}\u{629}\u{62A}\u{62B}\u{62C}\u{62D}\u{62E}\u{62F}",
    "\u{630}\u{631}\u{632}\u{633}\u{634}\u{635}\u{636}\u{637}\u{638}\u{639}\u{63A}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{640}\u{641}\u{642}\u{643}\u{644}\u{645}\u{646}\u{647}\u{648}\u{649}\u{64A}\u{64B}\u{64C}\u{64D}\u{64E}\u{64F}",
    "\u{650}\u{651}\u{652}\u{67E}\u{679}\u{686}\u{6D5}\u{6A4}\u{6AF}\u{688}\u{691}\u{FFFD}\u{FFFD}\u{FFFD}\u{698}\u{6D2}",
));

/// `x-MacCentralEurope`.
#[rustfmt::skip]
const X_MACCENTRALEUROPE: Table = Table(concat!(
    "\u{C4}\u{100}\u{101}\u{C9}\u{104}\u{D6}\u{DC}\u{E1}\u{105}\u{10C}\u{E4}\u{10D}\u{106}\u{107}\u{E9}\u{179}",
    "\u{17A}\u{10E}\u{ED}\u{10F}\u{112}\u{113}\u{116}\u{F3}\u{117}\u{F4}\u{F6}\u{F5}\u{FA}\u{11A}\u{11B}\u{FC}",
    "\u{2020}\u{B0}\u{118}\u{A3}\u{A7}\u{2022}\u{B6}\u{DF}\u{AE}\u{A9}\u{2122}\u{119}\u{A8}\u{2260}\u{123}\u{12E}",
    "\u{12F}\u{12A}\u{2264}\u{2265}\u{12B}\u{136}\u{2202}\u{2211}\u{142}\u{13B}\u{13C}\u{13D}\u{13E}\u{139}\u{13A}\u{145}",
    "\u{146}\u{143}\u{AC}\u{221A}\u{144}\u{147}\u{2206}\u{AB}\u{BB}\u{2026}\u{A0}\u{148}\u{150}\u{D5}\u{151}\u{14C}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{25CA}\u{14D}\u{154}\u{155}\u{158}\u{2039}\u{203A}\u{159}\u{156}",
    "\u{157}\u{160}\u{201A}\u{201E}\u{161}\u{15A}\u{15B}\u{C1}\u{164}\u{165}\u{CD}\u{17D}\u{17E}\u{16A}\u{D3}\u{D4}",
    "\u{16B}\u{16E}\u{DA}\u{16F}\u{170}\u{171}\u{172}\u{173}\u{DD}\u{FD}\u{137}\u{17B}\u{141}\u{17C}\u{122}\u{2C7}",
));

/// `x-MacCroatian`.
#[rustfmt::skip]
const X_MACCROATIAN: Table = Table(concat!(
    "\u{C4}\u{C5}\u{C7}\u{C9}\u{D1}\u{D6}\u{DC}\u{E1}\u{E0}\u{E2}\u{E4}\u{E3}\u{E5}\u{E7}\u{E9}\u{E8}",
    "\u{EA}\u{EB}\u{ED}\u{EC}\u{EE}\u{EF}\u{F1}\u{F3}\u{F2}\u{F4}\u{F6}\u{F5}\u{FA}\u{F9}\u{FB}\u{FC}",
    "\u{2020}\u{B0}\u{A2}\u{A3}\u{A7}\u{2022}\u{B6}\u{DF}\u{AE}\u{160}\u{2122}\u{B4}\u{A8}\u{2260}\u{17D}\u{D8}",
    "\u{221E}\u{B1}\u{2264}\u{2265}\u{2206}\u{B5}\u{2202}\u{2211}\u{220F}\u{161}\u{222B}\u{AA}\u{BA}\u{2126}\u{17E}\u{F8}",
    "\u{BF}\u{A1}\u{AC}\u{221A}\u{192}\u{2248}\u{106}\u{AB}\u{10C}\u{2026}\u{A0}\u{C0}\u{C3}\u{D5}\u{152}\u{153}",
    "\u{110}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{25CA}\u{F8FF}\u{A9}\u{2044}\u{A4}\u{2039}\u{203A}\u{C6}\u{BB}",
    "\u{2013}\u{B7}\u{201A}\u{201E}\u{2030}\u{C2}\u{107}\u{C1}\u{10D}\u{C8}\u{CD}\u{CE}\u{CF}\u{CC}\u{D3}\u{D4}",
    "\u{111}\u{D2}\u{DA}\u{DB}\u{D9}\u{131}\u{2C6}\u{2DC}\u{AF}\u{3C0}\u{CB}\u{2DA}\u{B8}\u{CA}\u{E6}\u{2C7}",
));

/// `x-MacCyrillic`.
#[rustfmt::skip]
const X_MACCYRILLIC: Table = Table(concat!(
    "\u{410}\u{411}\u{412}\u{413}\u{414}\u{415}\u{416}\u{417}\u{418}\u{419}\u{41A}\u{41B}\u{41C}\u{41D}\u{41E}\u{41F}",
    "\u{420}\u{421}\u{422}\u{423}\u{424}\u{425}\u{426}\u{427}\u{428}\u{429}\u{42A}\u{42B}\u{42C}\u{42D}\u{42E}\u{42F}",
    "\u{2020}\u{B0}\u{A2}\u{A3}\u{A7}\u{2022}\u{B6}\u{406}\u{AE}\u{A9}\u{2122}\u{402}\u{452}\u{2260}\u{403}\u{453}",
    "\u{221E}\u{B1}\u{2264}\u{2265}\u{456}\u{B5}\u{2202}\u{408}\u{404}\u{454}\u{407}\u{457}\u{409}\u{459}\u{40A}\u{45A}",
    "\u{458}\u{405}\u{AC}\u{221A}\u{192}\u{2248}\u{2206}\u{AB}\u{BB}\u{2026}\u{A0}\u{40B}\u{45B}\u{40C}\u{45C}\u{455}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{201E}\u{40E}\u{45E}\u{40F}\u{45F}\u{2116}\u{401}\u{451}\u{44F}",
    "\u{430}\u{431}\u{432}\u{433}\u{434}\u{435}\u{436}\u{437}\u{438}\u{439}\u{43A}\u{43B}\u{43C}\u{43D}\u{43E}\u{43F}",
    "\u{440}\u{441}\u{442}\u{443}\u{444}\u{445}\u{446}\u{447}\u{448}\u{449}\u{44A}\u{44B}\u{44C}\u{44D}\u{44E}\u{A4}",
));

/// `x-MacDingbat`.
#[rustfmt::skip]
const X_MACDINGBAT: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{4}\u{5}\u{6}\u{7}\u{8}\u{9}\u{A}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{14}\u{15}\u{16}\u{17}\u{18}\u{19}\u{1A}\u{1B}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{20}\u{2701}\u{2702}\u{2703}\u{2704}\u{260E}\u{2706}\u{2707}\u{2708}\u{2709}\u{261B}\u{261E}\u{270C}\u{270D}\u{270E}\u{270F}",
    "\u{2710}\u{2711}\u{2712}\u{2713}\u{2714}\u{2715}\u{2716}\u{2717}\u{2718}\u{2719}\u{271A}\u{271B}\u{271C}\u{271D}\u{271E}\u{271F}",
    "\u{2720}\u{2721}\u{2722}\u{2723}\u{2724}\u{2725}\u{2726}\u{2727}\u{2605}\u{2729}\u{272A}\u{272B}\u{272C}\u{272D}\u{272E}\u{272F}",
    "\u{2730}\u{2731}\u{2732}\u{2733}\u{2734}\u{2735}\u{2736}\u{2737}\u{2738}\u{2739}\u{273A}\u{273B}\u{273C}\u{273D}\u{273E}\u{273F}",
    "\u{2740}\u{2741}\u{2742}\u{2743}\u{2744}\u{2745}\u{2746}\u{2747}\u{2748}\u{2749}\u{274A}\u{274B}\u{25CF}\u{274D}\u{25A0}\u{274F}",
    "\u{2750}\u{2751}\u{2752}\u{25B2}\u{25BC}\u{25C6}\u{2756}\u{25D7}\u{2758}\u{2759}\u{275A}\u{275B}\u{275C}\u{275D}\u{275E}\u{7F}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{2761}\u{2762}\u{2763}\u{2764}\u{2765}\u{2766}\u{2767}\u{2663}\u{2666}\u{2665}\u{2660}\u{2460}\u{2461}\u{2462}\u{2463}",
    "\u{2464}\u{2465}\u{2466}\u{2467}\u{2468}\u{2469}\u{2776}\u{2777}\u{2778}\u{2779}\u{277A}\u{277B}\u{277C}\u{277D}\u{277E}\u{277F}",
    "\u{2780}\u{2781}\u{2782}\u{2783}\u{2784}\u{2785}\u{2786}\u{2787}\u{2788}\u{2789}\u{278A}\u{278B}\u{278C}\u{278D}\u{278E}\u{278F}",
    "\u{2790}\u{2791}\u{2792}\u{2793}\u{2794}\u{2192}\u{2194}\u{2195}\u{2798}\u{2799}\u{279A}\u{279B}\u{279C}\u{279D}\u{279E}\u{279F}",
    "\u{27A0}\u{27A1}\u{27A2}\u{27A3}\u{27A4}\u{27A5}\u{27A6}\u{27A7}\u{27A8}\u{27A9}\u{27AA}\u{27AB}\u{27AC}\u{27AD}\u{27AE}\u{27AF}",
    "\u{FFFD}\u{27B1}\u{27B2}\u{27B3}\u{27B4}\u{27B5}\u{27B6}\u{27B7}\u{27B8}\u{27B9}\u{27BA}\u{27BB}\u{27BC}\u{27BD}\u{27BE}\u{FFFD}",
));

/// `x-MacGreek`.
#[rustfmt::skip]
const X_MACGREEK: Table = Table(concat!(
    "\u{C4}\u{B9}\u{B2}\u{C9}\u{B3}\u{D6}\u{DC}\u{385}\u{E0}\u{E2}\u{E4}\u{384}\u{A8}\u{E7}\u{E9}\u{E8}",
    "\u{EA}\u{EB}\u{A3}\u{2122}\u{EE}\u{EF}\u{2022}\u{BD}\u{2030}\u{F4}\u{F6}\u{A6}\u{AD}\u{F9}\u{FB}\u{FC}",
    "\u{2020}\u{393}\u{394}\u{398}\u{39B}\u{39E}\u{3A0}\u{DF}\u{AE}\u{A9}\u{3A3}\u{3AA}\u{A7}\u{2260}\u{B0}\u{387}",
    "\u{391}\u{B1}\u{2264}\u{2265}\u{A5}\u{392}\u{395}\u{396}\u{397}\u{399}\u{39A}\u{39C}\u{3A6}\u{3AB}\u{3A8}\u{3A9}",
    "\u{3AC}\u{39D}\u{AC}\u{39F}\u{3A1}\u{2248}\u{3A4}\u{AB}\u{BB}\u{2026}\u{A0}\u{3A5}\u{3A7}\u{386}\u{388}\u{153}",
    "\u{2013}\u{2015}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{389}\u{38A}\u{38C}\u{38E}\u{3AD}\u{3AE}\u{3AF}\u{3CC}\u{38F}",
    "\u{3CD}\u{3B1}\u{3B2}\u{3C8}\u{3B4}\u{3B5}\u{3C6}\u{3B3}\u{3B7}\u{3B9}\u{3BE}\u{3BA}\u{3BB}\u{3BC}\u{3BD}\u{3BF}",
    "\u{3C0}\u{3CE}\u{3C1}\u{3C3}\u{3C4}\u{3B8}\u{3C9}\u{3C2}\u{3C7}\u{3C5}\u{3B6}\u{3CA}\u{3CB}\u{390}\u{3B0}\u{FFFD}",
));

/// `x-MacHebrew`.
#[rustfmt::skip]
const X_MACHEBREW: Table = Table(concat!(
    "\u{C4}\u{FB1F}\u{C7}\u{C9}\u{D1}\u{D6}\u{DC}\u{E1}\u{E0}\u{E2}\u{E4}\u{E3}\u{E5}\u{E7}\u{E9}\u{E8}",
    "\u{EA}\u{EB}\u{ED}\u{EC}\u{EE}\u{EF}\u{F1}\u{F3}\u{F2}\u{F4}\u{F6}\u{F5}\u{FA}\u{F9}\u{FB}\u{FC}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{20AA}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{201E}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{5BC}\u{FB4B}\u{FB35}\u{2026}\u{A0}\u{5B8}\u{5B7}\u{5B5}\u{5B6}\u{5B4}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{FB2A}\u{FB2B}\u{5BF}\u{5B0}\u{5B2}\u{5B1}\u{5BB}\u{5B9}\u{FFFD}\u{5B3}",
    "\u{5D0}\u{5D1}\u{5D2}\u{5D3}\u{5D4}\u{5D5}\u{5D6}\u{5D7}\u{5D8}\u{5D9}\u{5DA}\u{5DB}\u{5DC}\u{5DD}\u{5DE}\u{5DF}",
    "\u{5E0}\u{5E1}\u{5E2}\u{5E3}\u{5E4}\u{5E5}\u{5E6}\u{5E7}\u{5E8}\u{5E9}\u{5EA}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
));

/// `x-MacIceland`.
#[rustfmt::skip]
const X_MACICELAND: Table = Table(concat!(
    "\u{C4}\u{C5}\u{C7}\u{C9}\u{D1}\u{D6}\u{DC}\u{E1}\u{E0}\u{E2}\u{E4}\u{E3}\u{E5}\u{E7}\u{E9}\u{E8}",
    "\u{EA}\u{EB}\u{ED}\u{EC}\u{EE}\u{EF}\u{F1}\u{F3}\u{F2}\u{F4}\u{F6}\u{F5}\u{FA}\u{F9}\u{FB}\u{FC}",
    "\u{DD}\u{B0}\u{A2}\u{A3}\u{A7}\u{2022}\u{B6}\u{DF}\u{AE}\u{A9}\u{2122}\u{B4}\u{A8}\u{2260}\u{C6}\u{D8}",
    "\u{221E}\u{B1}\u{2264}\u{2265}\u{A5}\u{B5}\u{2202}\u{2211}\u{220F}\u{3C0}\u{222B}\u{AA}\u{BA}\u{2126}\u{E6}\u{F8}",
    "\u{BF}\u{A1}\u{AC}\u{221A}\u{192}\u{2248}\u{2206}\u{AB}\u{BB}\u{2026}\u{A0}\u{C0}\u{C3}\u{D5}\u{152}\u{153}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{25CA}\u{FF}\u{178}\u{2044}\u{A4}\u{D0}\u{F0}\u{DE}\u{FE}",
    "\u{FD}\u{B7}\u{201A}\u{201E}\u{2030}\u{C2}\u{CA}\u{C1}\u{CB}\u{C8}\u{CD}\u{CE}\u{CF}\u{CC}\u{D3}\u{D4}",
    "\u{F8FF}\u{D2}\u{DA}\u{DB}\u{D9}\u{131}\u{2C6}\u{2DC}\u{AF}\u{2D8}\u{2D9}\u{2DA}\u{B8}\u{2DD}\u{2DB}\u{2C7}",
));

/// `x-MacRoman`.
#[rustfmt::skip]
const X_MACROMAN: Table = Table(concat!(
    "\u{C4}\u{C5}\u{C7}\u{C9}\u{D1}\u{D6}\u{DC}\u{E1}\u{E0}\u{E2}\u{E4}\u{E3}\u{E5}\u{E7}\u{E9}\u{E8}",
    "\u{EA}\u{EB}\u{ED}\u{EC}\u{EE}\u{EF}\u{F1}\u{F3}\u{F2}\u{F4}\u{F6}\u{F5}\u{FA}\u{F9}\u{FB}\u{FC}",
    "\u{2020}\u{B0}\u{A2}\u{A3}\u{A7}\u{2022}\u{B6}\u{DF}\u{AE}\u{A9}\u{2122}\u{B4}\u{A8}\u{2260}\u{C6}\u{D8}",
    "\u{221E}\u{B1}\u{2264}\u{2265}\u{A5}\u{B5}\u{2202}\u{2211}\u{220F}\u{3C0}\u{222B}\u{AA}\u{BA}\u{3A9}\u{E6}\u{F8}",
    "\u{BF}\u{A1}\u{AC}\u{221A}\u{192}\u{2248}\u{2206}\u{AB}\u{BB}\u{2026}\u{A0}\u{C0}\u{C3}\u{D5}\u{152}\u{153}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{25CA}\u{FF}\u{178}\u{2044}\u{20AC}\u{2039}\u{203A}\u{FB01}\u{FB02}",
    "\u{2021}\u{B7}\u{201A}\u{201E}\u{2030}\u{C2}\u{CA}\u{C1}\u{CB}\u{C8}\u{CD}\u{CE}\u{CF}\u{CC}\u{D3}\u{D4}",
    "\u{F8FF}\u{D2}\u{DA}\u{DB}\u{D9}\u{131}\u{2C6}\u{2DC}\u{AF}\u{2D8}\u{2D9}\u{2DA}\u{B8}\u{2DD}\u{2DB}\u{2C7}",
));

/// `x-MacRomania`.
#[rustfmt::skip]
const X_MACROMANIA: Table = Table(concat!(
    "\u{C4}\u{C5}\u{C7}\u{C9}\u{D1}\u{D6}\u{DC}\u{E1}\u{E0}\u{E2}\u{E4}\u{E3}\u{E5}\u{E7}\u{E9}\u{E8}",
    "\u{EA}\u{EB}\u{ED}\u{EC}\u{EE}\u{EF}\u{F1}\u{F3}\u{F2}\u{F4}\u{F6}\u{F5}\u{FA}\u{F9}\u{FB}\u{FC}",
    "\u{2020}\u{B0}\u{A2}\u{A3}\u{A7}\u{2022}\u{B6}\u{DF}\u{AE}\u{A9}\u{2122}\u{B4}\u{A8}\u{2260}\u{102}\u{15E}",
    "\u{221E}\u{B1}\u{2264}\u{2265}\u{A5}\u{B5}\u{2202}\u{2211}\u{220F}\u{3C0}\u{222B}\u{AA}\u{BA}\u{2126}\u{103}\u{15F}",
    "\u{BF}\u{A1}\u{AC}\u{221A}\u{192}\u{2248}\u{2206}\u{AB}\u{BB}\u{2026}\u{A0}\u{C0}\u{C3}\u{D5}\u{152}\u{153}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{25CA}\u{FF}\u{178}\u{2044}\u{A4}\u{2039}\u{203A}\u{162}\u{163}",
    "\u{2021}\u{B7}\u{201A}\u{201E}\u{2030}\u{C2}\u{CA}\u{C1}\u{CB}\u{C8}\u{CD}\u{CE}\u{CF}\u{CC}\u{D3}\u{D4}",
    "\u{F8FF}\u{D2}\u{DA}\u{DB}\u{D9}\u{131}\u{2C6}\u{2DC}\u{AF}\u{2D8}\u{2D9}\u{2DA}\u{B8}\u{2DD}\u{2DB}\u{2C7}",
));

/// `x-MacSymbol`.
#[rustfmt::skip]
const X_MACSYMBOL: Table = Table(concat!(
    "\u{0}\u{1}\u{2}\u{3}\u{4}\u{5}\u{6}\u{7}\u{8}\u{9}\u{A}\u{B}\u{C}\u{D}\u{E}\u{F}",
    "\u{10}\u{11}\u{12}\u{13}\u{14}\u{15}\u{16}\u{17}\u{18}\u{19}\u{1A}\u{1B}\u{1C}\u{1D}\u{1E}\u{1F}",
    "\u{20}!\u{2200}#\u{2203}%&\u{220D}()\u{2217}+,\u{2212}./",
    "0123456789:;<=>?",
    "\u{2245}\u{391}\u{392}\u{3A7}\u{394}\u{395}\u{3A6}\u{393}\u{397}\u{399}\u{3D1}\u{39A}\u{39B}\u{39C}\u{39D}\u{39F}",
    "\u{3A0}\u{398}\u{3A1}\u{3A3}\u{3A4}\u{3A5}\u{3C2}\u{3A9}\u{39E}\u{3A8}\u{396}[\u{2234}]\u{22A5}_",
    "\u{F8E5}\u{3B1}\u{3B2}\u{3C7}\u{3B4}\u{3B5}\u{3C6}\u{3B3}\u{3B7}\u{3B9}\u{3D5}\u{3BA}\u{3BB}\u{3BC}\u{3BD}\u{3BF}",
    "\u{3C0}\u{3B8}\u{3C1}\u{3C3}\u{3C4}\u{3C5}\u{3D6}\u{3C9}\u{3BE}\u{3C8}\u{3B6}{|}\u{223C}\u{7F}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{20AC}\u{3D2}\u{2032}\u{2264}\u{2044}\u{221E}\u{192}\u{2663}\u{2666}\u{2665}\u{2660}\u{2194}\u{2190}\u{2191}\u{2192}\u{2193}",
    "\u{B0}\u{B1}\u{2033}\u{2265}\u{D7}\u{221D}\u{2202}\u{2022}\u{F7}\u{2260}\u{2261}\u{2248}\u{2026}\u{F8E6}\u{F8E7}\u{21B5}",
    "\u{2135}\u{2111}\u{211C}\u{2118}\u{2297}\u{2295}\u{2205}\u{2229}\u{222A}\u{2283}\u{2287}\u{2284}\u{2282}\u{2286}\u{2208}\u{2209}",
    "\u{2220}\u{2207}\u{AE}\u{A9}\u{2122}\u{220F}\u{221A}\u{22C5}\u{AC}\u{2227}\u{2228}\u{21D4}\u{21D0}\u{21D1}\u{21D2}\u{21D3}",
    "\u{22C4}\u{3008}\u{FFFD}\u{FFFD}\u{FFFD}\u{2211}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{F8F4}",
    "\u{F8FF}\u{3009}\u{222B}\u{2320}\u{FFFD}\u{2321}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
));

/// `x-MacThai`.
#[rustfmt::skip]
const X_MACTHAI: Table = Table(concat!(
    "\u{AB}\u{BB}\u{2026}\u{F88C}\u{F88F}\u{F892}\u{F895}\u{F898}\u{F88B}\u{F88E}\u{F891}\u{F894}\u{F897}\u{201C}\u{201D}\u{F899}",
    "\u{FFFD}\u{2022}\u{F884}\u{F889}\u{F885}\u{F886}\u{F887}\u{F888}\u{F88A}\u{F88D}\u{F890}\u{F893}\u{F896}\u{2018}\u{2019}\u{FFFD}",
    "\u{A0}\u{E01}\u{E02}\u{E03}\u{E04}\u{E05}\u{E06}\u{E07}\u{E08}\u{E09}\u{E0A}\u{E0B}\u{E0C}\u{E0D}\u{E0E}\u{E0F}",
    "\u{E10}\u{E11}\u{E12}\u{E13}\u{E14}\u{E15}\u{E16}\u{E17}\u{E18}\u{E19}\u{E1A}\u{E1B}\u{E1C}\u{E1D}\u{E1E}\u{E1F}",
    "\u{E20}\u{E21}\u{E22}\u{E23}\u{E24}\u{E25}\u{E26}\u{E27}\u{E28}\u{E29}\u{E2A}\u{E2B}\u{E2C}\u{E2D}\u{E2E}\u{E2F}",
    "\u{E30}\u{E31}\u{E32}\u{E33}\u{E34}\u{E35}\u{E36}\u{E37}\u{E38}\u{E39}\u{E3A}\u{FEFF}\u{200B}\u{2013}\u{2014}\u{E3F}",
    "\u{E40}\u{E41}\u{E42}\u{E43}\u{E44}\u{E45}\u{E46}\u{E47}\u{E48}\u{E49}\u{E4A}\u{E4B}\u{E4C}\u{E4D}\u{2122}\u{E4F}",
    "\u{E50}\u{E51}\u{E52}\u{E53}\u{E54}\u{E55}\u{E56}\u{E57}\u{E58}\u{E59}\u{AE}\u{A9}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
));

/// `x-MacTurkish`.
#[rustfmt::skip]
const X_MACTURKISH: Table = Table(concat!(
    "\u{C4}\u{C5}\u{C7}\u{C9}\u{D1}\u{D6}\u{DC}\u{E1}\u{E0}\u{E2}\u{E4}\u{E3}\u{E5}\u{E7}\u{E9}\u{E8}",
    "\u{EA}\u{EB}\u{ED}\u{EC}\u{EE}\u{EF}\u{F1}\u{F3}\u{F2}\u{F4}\u{F6}\u{F5}\u{FA}\u{F9}\u{FB}\u{FC}",
    "\u{2020}\u{B0}\u{A2}\u{A3}\u{A7}\u{2022}\u{B6}\u{DF}\u{AE}\u{A9}\u{2122}\u{B4}\u{A8}\u{2260}\u{C6}\u{D8}",
    "\u{221E}\u{B1}\u{2264}\u{2265}\u{A5}\u{B5}\u{2202}\u{2211}\u{220F}\u{3C0}\u{222B}\u{AA}\u{BA}\u{2126}\u{E6}\u{F8}",
    "\u{BF}\u{A1}\u{AC}\u{221A}\u{192}\u{2248}\u{2206}\u{AB}\u{BB}\u{2026}\u{A0}\u{C0}\u{C3}\u{D5}\u{152}\u{153}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{25CA}\u{FF}\u{178}\u{11E}\u{11F}\u{130}\u{131}\u{15E}\u{15F}",
    "\u{2021}\u{B7}\u{201A}\u{201E}\u{2030}\u{C2}\u{CA}\u{C1}\u{CB}\u{C8}\u{CD}\u{CE}\u{CF}\u{CC}\u{D3}\u{D4}",
    "\u{F8FF}\u{D2}\u{DA}\u{DB}\u{D9}\u{FFFD}\u{2C6}\u{2DC}\u{AF}\u{2D8}\u{2D9}\u{2DA}\u{B8}\u{2DD}\u{2DB}\u{2C7}",
));

/// `x-MacUkraine`.
#[rustfmt::skip]
const X_MACUKRAINE: Table = Table(concat!(
    "\u{410}\u{411}\u{412}\u{413}\u{414}\u{415}\u{416}\u{417}\u{418}\u{419}\u{41A}\u{41B}\u{41C}\u{41D}\u{41E}\u{41F}",
    "\u{420}\u{421}\u{422}\u{423}\u{424}\u{425}\u{426}\u{427}\u{428}\u{429}\u{42A}\u{42B}\u{42C}\u{42D}\u{42E}\u{42F}",
    "\u{2020}\u{B0}\u{490}\u{A3}\u{A7}\u{2022}\u{B6}\u{406}\u{AE}\u{A9}\u{2122}\u{402}\u{452}\u{2260}\u{403}\u{453}",
    "\u{221E}\u{B1}\u{2264}\u{2265}\u{456}\u{B5}\u{491}\u{408}\u{404}\u{454}\u{407}\u{457}\u{409}\u{459}\u{40A}\u{45A}",
    "\u{458}\u{405}\u{AC}\u{221A}\u{192}\u{2248}\u{2206}\u{AB}\u{BB}\u{2026}\u{A0}\u{40B}\u{45B}\u{40C}\u{45C}\u{455}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{F7}\u{201E}\u{40E}\u{45E}\u{40F}\u{45F}\u{2116}\u{401}\u{451}\u{44F}",
    "\u{430}\u{431}\u{432}\u{433}\u{434}\u{435}\u{436}\u{437}\u{438}\u{439}\u{43A}\u{43B}\u{43C}\u{43D}\u{43E}\u{43F}",
    "\u{440}\u{441}\u{442}\u{443}\u{444}\u{445}\u{446}\u{447}\u{448}\u{449}\u{44A}\u{44B}\u{44C}\u{44D}\u{44E}\u{A4}",
));

/// `x-windows-874`.
#[rustfmt::skip]
const X_WINDOWS_874: Table = Table(concat!(
    "\u{20AC}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{2026}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{FFFD}\u{2018}\u{2019}\u{201C}\u{201D}\u{2022}\u{2013}\u{2014}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
    "\u{A0}\u{E01}\u{E02}\u{E03}\u{E04}\u{E05}\u{E06}\u{E07}\u{E08}\u{E09}\u{E0A}\u{E0B}\u{E0C}\u{E0D}\u{E0E}\u{E0F}",
    "\u{E10}\u{E11}\u{E12}\u{E13}\u{E14}\u{E15}\u{E16}\u{E17}\u{E18}\u{E19}\u{E1A}\u{E1B}\u{E1C}\u{E1D}\u{E1E}\u{E1F}",
    "\u{E20}\u{E21}\u{E22}\u{E23}\u{E24}\u{E25}\u{E26}\u{E27}\u{E28}\u{E29}\u{E2A}\u{E2B}\u{E2C}\u{E2D}\u{E2E}\u{E2F}",
    "\u{E30}\u{E31}\u{E32}\u{E33}\u{E34}\u{E35}\u{E36}\u{E37}\u{E38}\u{E39}\u{E3A}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{E3F}",
    "\u{E40}\u{E41}\u{E42}\u{E43}\u{E44}\u{E45}\u{E46}\u{E47}\u{E48}\u{E49}\u{E4A}\u{E4B}\u{E4C}\u{E4D}\u{E4E}\u{E4F}",
    "\u{E50}\u{E51}\u{E52}\u{E53}\u{E54}\u{E55}\u{E56}\u{E57}\u{E58}\u{E59}\u{E5A}\u{E5B}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
));

/// The table of a single-byte Java charset, by canonical name, when Xerces's map does not name it.
pub(super) fn single_byte(canonical: &str) -> Option<&'static Table> {
    Some(match canonical {
        "IBM-Thai" => &IBM_THAI,
        "ISO-8859-16" => &ISO_8859_16,
        "JIS_X0201" => &JIS_X0201,
        "KOI8-U" => &KOI8_U,
        "x-IBM1006" => &X_IBM1006,
        "x-IBM1025" => &X_IBM1025,
        "x-IBM1046" => &X_IBM1046,
        "x-IBM1097" => &X_IBM1097,
        "x-IBM1098" => &X_IBM1098,
        "x-IBM1112" => &X_IBM1112,
        "x-IBM1122" => &X_IBM1122,
        "x-IBM1123" => &X_IBM1123,
        "x-IBM1124" => &X_IBM1124,
        "x-IBM1129" => &X_IBM1129,
        "x-IBM1166" => &X_IBM1166,
        "x-IBM737" => &X_IBM737,
        "x-IBM833" => &X_IBM833,
        "x-IBM856" => &X_IBM856,
        "x-IBM874" => &X_IBM874,
        "x-IBM875" => &X_IBM875,
        "x-IBM921" => &X_IBM921,
        "x-IBM922" => &X_IBM922,
        "x-iso-8859-11" => &X_ISO_8859_11,
        "x-MacArabic" => &X_MACARABIC,
        "x-MacCentralEurope" => &X_MACCENTRALEUROPE,
        "x-MacCroatian" => &X_MACCROATIAN,
        "x-MacCyrillic" => &X_MACCYRILLIC,
        "x-MacDingbat" => &X_MACDINGBAT,
        "x-MacGreek" => &X_MACGREEK,
        "x-MacHebrew" => &X_MACHEBREW,
        "x-MacIceland" => &X_MACICELAND,
        "x-MacRoman" => &X_MACROMAN,
        "x-MacRomania" => &X_MACROMANIA,
        "x-MacSymbol" => &X_MACSYMBOL,
        "x-MacThai" => &X_MACTHAI,
        "x-MacTurkish" => &X_MACTURKISH,
        "x-MacUkraine" => &X_MACUKRAINE,
        "x-windows-874" => &X_WINDOWS_874,
        _ => return None,
    })
}
