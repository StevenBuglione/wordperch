import 'package:material_ui/material_ui.dart';

import '../../data/discovery.dart';
import '../../kit.dart';
import '../book_overview.dart';
import '../book_year.dart';
import '../front/fact_strip.dart';
import '../front/reading_length.dart';
import '../i18n/language.dart';
import '../reading_time.dart';

List<FactCell> bookFacts(BuildContext context, Details detail) {
  final words = context.words;
  final book = detail.book;
  final left = book.status == 'reading' ? minutesLeft(context, book) : null;
  final genre = detail.genres.firstOrNull;
  return [
    if (readingLength(context, book) case final length?)
      (
        label: words.libraryReadingTime,
        value: length,
        note: left == null
            ? null
            : timeLeft(words, spellMinutes(context, left)!),
      ),
    if (detail.count case final count?)
      (label: words.libraryBookChapters, value: '$count', note: null),
    if (firstYear(context, book) case final year?)
      (label: words.addingFactFirstPublished, value: year, note: null),
    if (genre != null)
      (
        label: words.libraryGenre,
        value: genre[0].toUpperCase() + genre.substring(1),
        note: null,
      ),
    if (ratingName(context, book) case final rating?)
      (label: words.libraryShelfRuleRating, value: rating, note: null),
  ];
}

class FactColumn extends StatelessWidget {
  const FactColumn(this.cells, {super.key});
  final List<FactCell> cells;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      border: BorderDirectional(
        start: BorderSide(
          color: Tones.of(context).ink.withValues(alpha: .16),
          width: .8,
        ),
      ),
    ),
    child: Padding(
      padding: const EdgeInsetsDirectional.only(start: 28),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 20,
        children: [for (final cell in cells) FactFace(cell)],
      ),
    ),
  );
}

class FactsAbove extends InheritedWidget {
  const FactsAbove({required this.shown, required super.child, super.key});
  final bool shown;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<FactsAbove>()?.shown ?? false;

  @override
  bool updateShouldNotify(FactsAbove old) => old.shown != shown;
}
