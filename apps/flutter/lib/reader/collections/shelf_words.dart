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

String shelfRule(
  ReaderStrings w,
  ShelfDraft draft,
  String field, [
  Map<String, String> libraries = const {},
]) {
  final picked = draft.selected[field]!;
  final count = picked.length;
  if (count == 0) return '';
  final names = switch (field) {
    'genres' => picked,
    'authors' => [w.libraryShelfRuleAuthors(count, count)],
    'series' => [w.libraryShelfRuleSeries(count, count)],
    _ => [
      for (final e
          in (field == 'libraries' ? libraries : shelfChoices(w, field))
              .entries)
        if (picked.contains(e.key)) e.value,
    ],
  };
  return names.isEmpty ? '' : names.reduce(w.libraryShelfRuleOr);
}

String shelfRules(
  ReaderStrings w,
  ShelfDraft draft, [
  Map<String, String> libraries = const {},
]) {
  final ShelfDraft(:days, :min, :max) = draft;
  final parts = [
    for (final field in ['genres', 'authors', 'series'])
      shelfRule(w, draft, field),
    for (final field in ShelfDraft.choices.keys) shelfRule(w, draft, field),
    if (days != null)
      shelfAges(w)[days] ?? w.libraryShelfRuleAddedDays(days, days),
    if (min.isNotEmpty && max.isNotEmpty)
      w.libraryShelfRuleHoursBetween(min, max)
    else if (max.isNotEmpty)
      w.libraryShelfRuleHoursUnder(max)
    else if (min.isNotEmpty)
      w.libraryShelfRuleHoursOver(min),
    shelfRule(w, draft, 'libraries', libraries),
  ].where((part) => part.isNotEmpty);
  return parts.isEmpty ? w.libraryShelfEveryBook : parts.join(' · ');
}
