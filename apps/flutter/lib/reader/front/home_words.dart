import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';

const _months = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];

final _dated = RegExp(
  '^(Until|On|Halloween is on|Thanksgiving is on|Christmas is on|'
  'A new year begins on|Valentine\'s Day is) (${_months.join('|')}) '
  r'(\d{1,2})$',
);

const _because = 'Because you read ';

String homeTitle(BuildContext context, String id, String title) {
  final words = context.words;
  return switch (id) {
    'also' => words.libraryAlsoOpen,
    'upnext' => words.libraryUpNext,
    'recent' => words.libraryRecentlyAddedHeading,
    'borrowed' => words.appRowBorrowed,
    'authors' => words.appRowAuthors,
    'shelf' => words.appRowShelf,
    'because' when title.startsWith(_because) => words.libraryBecauseYouRead(
      title.substring(_because.length),
    ),
    'lead' || 'season' => _season(words, title),
    _ => title,
  };
}

String _season(ReaderStrings words, String title) => switch (title) {
  'For October nights' => words.librarySeasonHalloween,
  'Cozy reads for Thanksgiving' => words.librarySeasonThanksgiving,
  'Holiday reads' => words.librarySeasonHoliday,
  'A fresh start' => words.librarySeasonNewYear,
  'Love stories' => words.librarySeasonLove,
  'Back to school' => words.librarySeasonSchool,
  'For winter evenings' => words.librarySeasonWinter,
  'Spring reads' => words.librarySeasonSpring,
  'Summer reads' => words.librarySeasonSummer,
  'Autumn reads' => words.librarySeasonAutumn,
  _ => title,
};

String? homeWhy(BuildContext context, String? why) {
  if (why == null) return null;
  final words = context.words;
  if (_dated.firstMatch(why) case final found?) {
    final day = MaterialLocalizations.of(context).formatShortMonthDay(
      DateTime(
        DateTime.now().year,
        _months.indexOf(found[2]!) + 1,
        int.parse(found[3]!),
      ),
    );
    return switch (found[1]!) {
      'Until' => words.librarySeasonUntil(day),
      'On' => words.librarySeasonOn(day),
      'Halloween is on' => words.librarySeasonHalloweenOn(day),
      'Thanksgiving is on' => words.librarySeasonThanksgivingOn(day),
      'Christmas is on' => words.librarySeasonChristmasOn(day),
      'A new year begins on' => words.librarySeasonNewYearOn(day),
      _ => words.librarySeasonValentinesOn(day),
    };
  }
  return switch (why) {
    "It's back-to-school season" => words.librarySeasonItIsSchool,
    "It's still the holidays" => words.librarySeasonItIsHolidays,
    "It's a new year" => words.librarySeasonItIsNewYear,
    "It's winter" => words.librarySeasonItIsWinter,
    "It's spring" => words.librarySeasonItIsSpring,
    "It's summer" => words.librarySeasonItIsSummer,
    "It's autumn" => words.librarySeasonItIsAutumn,
    "Pinned by your server's owner" => words.librarySeasonPinned,
    _ => why,
  };
}
