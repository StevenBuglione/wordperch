import '../../domain/shelf_draft.dart';
import '../i18n/language.dart';

Map<String, String> shelfChoices(ReaderStrings w, String field) =>
    switch (field) {
      'states' => {
        'unread': w.libraryUnreadShort,
        'reading': w.libraryFilterReading,
        'finished': w.libraryStatusFinished,
      },
      'formats' => {
        'epub': w.libraryShelfFormatEpub,
        'pdf': w.libraryShelfFormatPdf,
        'comic': w.libraryShelfFormatComics,
      },
      _ => {
        'loved': w.libraryFinishedLoved,
        'liked': w.libraryFinishedLiked,
        'not': w.libraryFinishedNotForMe,
        'unrated': w.libraryShelfNotRated,
      },
    };

Map<int, String> shelfAges(ReaderStrings w) => {
  0: w.libraryShelfAddedAny,
  7: w.libraryShelfAddedWeek,
  30: w.libraryShelfAddedMonth,
  90: w.libraryShelfAddedThreeMonths,
  365: w.libraryShelfAddedYear,
};

String shelfProblem(ReaderStrings w, ShelfProblem problem) => switch (problem) {
  ShelfProblem.hours => w.libraryShelfProblemHours,
  ShelfProblem.hoursOrder => w.libraryShelfProblemHoursOrder,
  ShelfProblem.tooMany => w.libraryShelfProblemTooMany(ShelfDraft.mostValues),
  ShelfProblem.name => w.libraryShelfProblemName,
  ShelfProblem.nameLong => w.libraryShelfProblemNameLong,
  ShelfProblem.description => w.libraryShelfProblemDescription,
};

String shelfRules(
  ReaderStrings w,
  ShelfDraft draft, [
  Map<String, String> libraries = const {},
]) {
  final ShelfDraft(:selected, :days, :min, :max) = draft;
  String either(Iterable<String> names) =>
      names.isEmpty ? '' : names.reduce(w.libraryShelfRuleOr);
  Iterable<String> picked(String field, Map<String, String> names) => names
      .entries
      .where((e) => selected[field]!.contains(e.key))
      .map((e) => e.value);
  final writers = selected['authors']!.length;
  final series = selected['series']!.length;
  final parts = [
    either(selected['genres']!),
    if (writers > 0) w.libraryShelfRuleAuthors(writers, writers),
    if (series > 0) w.libraryShelfRuleSeries(series, series),
    for (final key in ShelfDraft.choices.keys)
      either(picked(key, shelfChoices(w, key))),
    if (days != null)
      shelfAges(w)[days] ?? w.libraryShelfRuleAddedDays(days, days),
    if (min.isNotEmpty && max.isNotEmpty)
      w.libraryShelfRuleHoursBetween(min, max)
    else if (max.isNotEmpty)
      w.libraryShelfRuleHoursUnder(max)
    else if (min.isNotEmpty)
      w.libraryShelfRuleHoursOver(min),
    either(picked('libraries', libraries)),
  ].where((part) => part.isNotEmpty);
  return parts.isEmpty ? w.libraryShelfEveryBook : parts.join(' · ');
}
