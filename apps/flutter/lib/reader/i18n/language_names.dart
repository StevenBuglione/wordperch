import '../../data/api/models.g.dart' show SpeechVoice;
import 'language.dart';

Map<String, String> languageNames(ReaderStrings w) => {
  'en': w.libraryLanguageEn,
  'fr': w.libraryLanguageFr,
  'de': w.libraryLanguageDe,
  'es': w.libraryLanguageEs,
  'it': w.libraryLanguageIt,
  'pt': w.libraryLanguagePt,
  'nl': w.libraryLanguageNl,
  'ja': w.libraryLanguageJa,
  'zh': w.libraryLanguageZh,
  'ru': w.libraryLanguageRu,
  'la': w.libraryLanguageLa,
  'el': w.libraryLanguageEl,
  'sv': w.libraryLanguageSv,
  'pl': w.libraryLanguagePl,
};

String? _spoken(SpeechVoice voice) =>
    voice.language?.toLowerCase().split(RegExp('[-_]')).first;

String? voiceLanguage(
  ReaderStrings w,
  List<SpeechVoice> voices,
  SpeechVoice voice,
) => voices.map(_spoken).nonNulls.toSet().length > 1
    ? languageNames(w)[_spoken(voice)]
    : null;
