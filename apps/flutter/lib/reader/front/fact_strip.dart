import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/text_ruler.dart';
import '../book_year.dart';
import '../i18n/language.dart';
import '../reading_time.dart';
import 'parts.dart';
import 'reading_length.dart';
import 'series_order.dart';

typedef FactCell = ({String label, String value, String? note});

FactCell? readingTimeFact(BuildContext context, List<CatalogBook> books) {
  final words = context.words;
  final lengths = [for (final book in books) readingMinutes(context, book)];
  if (lengths.isEmpty || lengths.any((one) => one == null)) return null;
  final total = lengths.fold(0, (sum, one) => sum + one!);
  if (total < 60) return null;
  final left = books.fold(
    0,
    (sum, book) => sum + (minutesLeft(context, book) ?? 0),
  );
  return (
    label: words.libraryReadingTime,
    value: spelledTime(words, total, rounded: true),
    note: books.every((b) => b.status == 'unread')
        ? null
        : left == 0
        ? words.libraryAllRead
        : words.libraryTimeLeft(spelledTime(words, left, rounded: true)),
  );
}

FactCell? livedFact(BuildContext context, CollectionDetail author) {
  final words = context.words;
  String year(int value) => yearName(context, value);
  return switch ((author.years?.born, author.years?.died)) {
    (final born?, final died?) => (
      label: words.libraryLived,
      value: '${year(born)}–${year(died)}',
      note: null,
    ),
    (final born?, null) => (
      label: words.libraryBorn,
      value: year(born),
      note: null,
    ),
    (null, final died?) => (
      label: words.libraryDied,
      value: year(died),
      note: null,
    ),
    _ => null,
  };
}

List<FactCell> seriesFacts(
  BuildContext context,
  CollectionDetail series,
  SeriesOrder order,
) {
  final words = context.words;
  final whole = order.ordered.length;
  final held = order.ordered.where((v) => v.book != null).length;
  final from = series.publishedFrom, to = series.publishedTo;
  return [
    (
      label: words.libraryBooks,
      value: grouped(context, held < whole ? whole : order.books.length),
      note: held < whole
          ? words.libraryOnYourShelf(grouped(context, held))
          : null,
    ),
    ?readingTimeFact(context, order.books),
    if (from != null && to != null)
      (
        label: words.libraryWritten,
        value: {yearName(context, from), yearName(context, to)}.join('–'),
        note: null,
      ),
    if (series.genres.firstOrNull case final genre?)
      (label: words.libraryGenre, value: genre, note: null),
    if (order.volumes
            .where(
              (v) => v.book != null && ratingName(context, v.book!) != null,
            )
            .lastOrNull
        case final rated?)
      (
        label: words.libraryShelfRuleRating,
        value: ratingName(context, rated.book!)!,
        note: switch (rated.spoken) {
          final number? => words.libraryVolume(number),
          null => rated.book!.title,
        },
      ),
  ];
}

class FactStrip extends StatelessWidget {
  const FactStrip(this.cells, {this.contained = false, super.key});
  final List<FactCell> cells;
  final bool contained;

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.5,
    child: Builder(
      builder: (context) => contained
          ? Padding(
              padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
              child: LayoutBuilder(
                builder: (context, box) => _long(context) <= box.maxWidth
                    ? _line(context)
                    : _rows(context),
              ),
            )
          : SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              clipBehavior: Clip.none,
              padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
              child: _line(context),
            ),
    ),
  );

  static const _between = 29.0;

  double _long(BuildContext context) {
    final ruler = TextRuler(context);
    var whole = _between * (cells.length - 1) + 1;
    for (final cell in cells) {
      whole += [
        ruler.width(cell.label, PhoneText.note.size, tracking: -.05),
        ruler.width(
          cell.value,
          PhoneText.lead.size,
          weight: FontWeight.w600,
          tracking: -.45,
        ),
        if (cell.note case final note?)
          ruler.width(note, PhoneText.note.size, tracking: -.05),
      ].reduce(math.max);
    }
    ruler.dispose();
    return whole;
  }

  Widget _rows(BuildContext context) {
    final across = (cells.length / 2).ceil();
    return Table(
      children: [
        for (var row = 0; row < cells.length; row += across)
          TableRow(
            children: [
              for (var i = row; i < row + across; i++)
                Padding(
                  padding: EdgeInsets.only(top: row > 0 ? 16 : 0),
                  child: i < cells.length
                      ? FactFace(cells[i])
                      : const SizedBox.shrink(),
                ),
            ],
          ),
      ],
    );
  }

  Widget _line(BuildContext context) => IntrinsicHeight(
    child: Row(
      children: [
        for (final (i, cell) in cells.indexed) ...[
          if (i > 0)
            VerticalDivider(
              width: _between,
              thickness: .6,
              indent: 6,
              endIndent: 6,
              color: Tones.of(context).ink.withValues(alpha: .2),
            ),
          FactFace(cell),
        ],
      ],
    ),
  );
}

class FactFace extends StatelessWidget {
  const FactFace(this.cell, {super.key});
  final FactCell cell;

  @override
  Widget build(BuildContext context) => MergeSemantics(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          cell.label,
          PhoneText.note.size,
          color: quietOnTint(context),
          tracking: -.05,
        ),
        gap(2),
        text(
          cell.value,
          PhoneText.lead.size,
          weight: FontWeight.w600,
          tracking: -.45,
        ),
        if (cell.note case final note?) ...[
          gap(1),
          text(
            note,
            PhoneText.note.size,
            color: quietOnTint(context),
            tracking: -.05,
          ),
        ],
      ],
    ),
  );
}
