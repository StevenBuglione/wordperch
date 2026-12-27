import '../../data/watching.dart';
import '../i18n/language.dart';
import '../i18n/language_names.dart';

Map<String, String> _languages(ReaderStrings w) => {
  ...languageNames(w),
  'ar': w.watchLanguageAr,
  'bg': w.watchLanguageBg,
  'ca': w.watchLanguageCa,
  'cs': w.watchLanguageCs,
  'da': w.watchLanguageDa,
  'fa': w.watchLanguageFa,
  'fi': w.watchLanguageFi,
  'he': w.watchLanguageHe,
  'hi': w.watchLanguageHi,
  'hr': w.watchLanguageHr,
  'hu': w.watchLanguageHu,
  'id': w.watchLanguageId,
  'ko': w.watchLanguageKo,
  'no': w.watchLanguageNo,
  'ro': w.watchLanguageRo,
  'sk': w.watchLanguageSk,
  'sl': w.watchLanguageSl,
  'sr': w.watchLanguageSr,
  'th': w.watchLanguageTh,
  'tr': w.watchLanguageTr,
  'uk': w.watchLanguageUk,
  'vi': w.watchLanguageVi,
};

String? _region(ReaderStrings w, String tag) => switch (tag) {
  'pt-br' => w.watchLanguagePtBr,
  'zh-hant' || 'zh-tw' || 'zh-hk' => w.watchLanguageZhHant,
  'zh-hans' || 'zh-cn' => w.watchLanguageZhHans,
  _ => null,
};

String? _language(ReaderStrings w, String? given) {
  final tag = given?.toLowerCase().replaceAll('_', '-') ?? '';
  final code = tag.split('-').first;
  if (code.isEmpty || code == 'und') return null;
  return _region(w, tag) ??
      _languages(w)[_short[code] ?? code] ??
      code.toUpperCase();
}

String _named(ReaderStrings w, FilmTrack one, int index) {
  final language = _language(w, one.language), own = one.name?.trim() ?? '';
  final repeats =
      language != null && own.toLowerCase().contains(language.toLowerCase());
  final parts = [
    if (language != null && !repeats) language,
    if (own.isNotEmpty) own,
  ];
  return [
    if (parts.isEmpty) w.watchTrackNumber(index + 1) else ...parts,
    if (one.forced) w.watchForced,
    if (one.sounds) w.watchWithSounds,
  ].join(' · ');
}

List<String> trackNames(ReaderStrings words, List<FilmTrack> tracks) {
  final seen = <String, int>{};
  return [
    for (final (i, one) in tracks.indexed)
      switch (_named(words, one, i)) {
        final name => switch (seen[name] = (seen[name] ?? 0) + 1) {
          1 => name,
          final again => '$name $again',
        },
      },
  ];
}

const _short = {
  'eng': 'en',
  'fra': 'fr',
  'fre': 'fr',
  'deu': 'de',
  'ger': 'de',
  'spa': 'es',
  'ita': 'it',
  'por': 'pt',
  'nld': 'nl',
  'dut': 'nl',
  'jpn': 'ja',
  'zho': 'zh',
  'chi': 'zh',
  'rus': 'ru',
  'lat': 'la',
  'ell': 'el',
  'gre': 'el',
  'swe': 'sv',
  'pol': 'pl',
  'ara': 'ar',
  'bul': 'bg',
  'cat': 'ca',
  'ces': 'cs',
  'cze': 'cs',
  'dan': 'da',
  'fas': 'fa',
  'per': 'fa',
  'fin': 'fi',
  'heb': 'he',
  'hin': 'hi',
  'hrv': 'hr',
  'hun': 'hu',
  'ind': 'id',
  'kor': 'ko',
  'nor': 'no',
  'nob': 'no',
  'nno': 'no',
  'nb': 'no',
  'nn': 'no',
  'ron': 'ro',
  'rum': 'ro',
  'slk': 'sk',
  'slo': 'sk',
  'slv': 'sl',
  'srp': 'sr',
  'tha': 'th',
  'tur': 'tr',
  'ukr': 'uk',
  'vie': 'vi',
};
