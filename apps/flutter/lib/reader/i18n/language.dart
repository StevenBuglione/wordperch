import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../../domain/figures.dart';
import '../../domain/quotation.dart';

part 'messages.g.dart';

const readerLocales = [
  Locale('en'),
  Locale('es'),
  if (kDebugMode) Locale('en', 'XA'),
];

const deviceLanguage = 'device';

Locale? languageLocale(String tag) {
  return readerLocales.where((l) => l.toLanguageTag() == tag).firstOrNull;
}

ReaderStrings _shown = const ReaderStrings('en');
ReaderStrings get shownWords => _shown;

class ReaderStringsDelegate extends LocalizationsDelegate<ReaderStrings> {
  const ReaderStringsDelegate();
  @override
  bool isSupported(Locale locale) => readerLocales.contains(locale);
  @override
  Future<ReaderStrings> load(Locale locale) =>
      SynchronousFuture(_shown = ReaderStrings(locale.toLanguageTag()));
  @override
  bool shouldReload(ReaderStringsDelegate old) => false;
}

typedef Worded = String Function(ReaderStrings w);
typedef Retold = String? Function(ReaderStrings w);

extension SourceLanguage on ReaderStrings {
  bool get asWritten => _language == 'en';
  String get language => _language;
  String midway(String said) => _language == 'es' && said.isNotEmpty
      ? '${said[0].toLowerCase()}${said.substring(1)}'
      : said;
  String quoted(String said) => quotedIn(_language, said);
  String quotedOnce(String said) => opensWithQuote(said) ? said : quoted(said);
  String figures(String written) => figuresIn(_language, written);
  String _counted(Object? number) =>
      number is int ? figures(groupedCount(number)) : '$number';
  String get keyboardLetters => _language == 'es'
      ? 'abcdefghijklmnñopqrstuvwxyz'
      : 'abcdefghijklmnopqrstuvwxyz';
}

extension ReaderCopy on BuildContext {
  ReaderStrings get words =>
      Localizations.of<ReaderStrings>(this, ReaderStrings) ??
      const ReaderStrings('en');

  void followLanguage() => Localizations.localeOf(this);
}
