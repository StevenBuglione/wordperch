import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../domain/chat_shelf.dart' show daysSince;
import '../../domain/wire_values.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/whole_words.dart';
import '../cover_press.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../loan_actions.dart';
import '../shelves.dart';
import '../wide/room.dart';
import 'cover_faces.dart';
import 'home_words.dart';
import 'parts.dart';
import 'reading_length.dart';
import 'seated_cover.dart';
import 'sideways.dart';
import 'step_scroll.dart';

typedef SeriesFacts = Future<Json?> Function(String book);

class NextInSeries extends StatelessWidget {
  const NextInSeries(
    this.session,
    this.books,
    this.open,
    this.facts, {
    super.key,
  });
  final LibrarySession session;
  final List<CatalogBook> books;
  final BookAction open;
  final SeriesFacts facts;

  static const most = 4;
  bool get sideways => books.length > 1;

  @override
  Widget build(BuildContext context) {
    final shown = books.take(most).toList();
    final room = pageRoom(context);
    if (shown.length == 1) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: _NextCard(session, shown.first, open, facts),
      );
    }
    final width = displayOf(context).abreast
        ? (room - WideRoom.sideOf(context) + UiEdge.page - 12) / 2
        : room - 24;
    return SidewaysShelf(
      ('series', shown.first.id),
      physics: StepPhysics(width + 12),
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: IntrinsicHeight(
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 12,
          children: [
            for (final book in shown)
              SizedBox(
                width: width,
                child: _NextCard(session, book, open, facts),
              ),
          ],
        ),
      ),
    );
  }
}

class _NextCard extends StatelessWidget {
  const _NextCard(this.session, this.book, this.open, this.facts);
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final SeriesFacts facts;

  @override
  Widget build(BuildContext context) {
    final large = largeText(context);
    return CoverTinted(
      session,
      CoverRef.of(book),
      (context, tint) => CoverPress(
        session,
        book,
        '${book.title}, ${context.words.libraryNextInYourSeries}',
        () => open(book),
        Container(
          padding: const EdgeInsets.fromLTRB(20, 20, 18, 20),
          decoration: BoxDecoration(
            color: tint,
            borderRadius: BorderRadius.circular(UiCorner.group),
          ),
          child: Flex(
            direction: large ? Axis.vertical : Axis.horizontal,
            crossAxisAlignment: large
                ? CrossAxisAlignment.start
                : CrossAxisAlignment.end,
            mainAxisSize: MainAxisSize.min,
            spacing: 18,
            children: [
              SeatedCover(session, CoverRef.of(book), large ? 128 : 186),
              Flexible(
                child: FutureBuilder(
                  key: ValueKey(book.id),
                  future: facts(book.id),
                  builder: (context, found) => _words(context, found.data),
                ),
              ),
            ],
          ),
        ),
        radius: UiCorner.group,
        grow: false,
      ),
    );
  }

  Widget _words(BuildContext context, Json? series) {
    final words = context.words;
    final note = quietOnTint(context);
    final large = largeText(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        text(
          words.libraryNextInYourSeries,
          PhoneText.second.size,
          color: note,
          height: 1.2,
          tracking: -.2,
        ),
        gap(6),
        WholeWords(
          book.title,
          PhoneText.heading.size,
          room: pageRoom(context, large ? 62 : 206),
          weight: FontWeight.w700,
          tracking: -.65,
          height: 1.1,
          lines: large ? 6 : 4,
        ),
        gap(6),
        if (finishedBefore(context, series) ?? book.author case final line?)
          text(line, PhoneText.second.size, height: 1.3, tracking: -.2),
        gap(12),
        text(
          nextStanding(context, book, series),
          PhoneText.note.size,
          color: note,
        ),
      ],
    );
  }
}

num? _number(Object? value) => value is num ? value : null;

String? finishedBefore(BuildContext context, Json? series) {
  final here = _number(series?['number']);
  if (here == null) return null;
  final earlier = [
    for (final row in objects(series, 'books'))
      if (row['status'] == 'finished' &&
          (_number(row['number']) ?? here) < here)
        row,
  ]..sort((a, b) => (a['number'] as num).compareTo(b['number'] as num));
  final last = earlier.lastOrNull;
  if (last == null) return null;
  final words = context.words;
  final title = last['title'] as String;
  final ended = last['finishedAt'] as int?;
  if (ended == null) return words.libraryYouFinished(title);
  final day = DateTime.fromMillisecondsSinceEpoch(ended * 1000);
  final now = DateTime.now();
  final locale = MaterialLocalizations.of(context);
  if (daysSince(day, now) >= 180) return words.libraryYouFinished(title);
  return words.libraryYouFinishedOn(
    title,
    daysSince(day, now) < 7
        ? locale.formatFullDate(day).split(',').first
        : locale.formatShortMonthDay(day),
  );
}

String nextStanding(BuildContext context, CatalogBook book, Json? series) {
  final words = context.words;
  final number = _number(series?['number']);
  final count = objects(series, 'books').length;
  final spoken = number == null
      ? null
      : number % 1 == 0
      ? '${number.toInt()}'
      : words.figures('$number');
  return [
    if (spoken != null)
      number! <= count
          ? words.libraryVolumeOf(spoken, '$count')
          : words.libraryVolume(spoken),
    ?readingLength(context, book),
  ].join('  ·  ');
}

List<Json> objects(Json? data, String key) => [
  for (final row in data?[key] as List? ?? const [])
    if (row is Map) row.cast<String, dynamic>(),
];

class HomeShelf extends StatelessWidget {
  const HomeShelf(
    this.session,
    this.title,
    this.books,
    this.open, {
    this.all,
    this.timed = false,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final List<CatalogBook> books;
  final BookAction open;
  final VoidCallback? all;
  final bool timed;

  static const most = 12;

  @override
  Widget build(BuildContext context) {
    final shown = books.take(most).toList();
    final led =
        timed && shown.every((book) => readingLength(context, book) != null);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        FrontHeading(title, open: all),
        SidewaysShelf(
          ('shelf', title),
          key: PageStorageKey(('home-shelf', title)),
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 18,
            children: [
              for (final book in shown)
                _ShelfCover(
                  session,
                  book,
                  open,
                  led: led,
                  timed: timed,
                  key: ValueKey(book.id),
                ),
            ],
          ),
        ),
      ],
    );
  }
}

class _ShelfCover extends StatelessWidget {
  const _ShelfCover(
    this.session,
    this.book,
    this.open, {
    required this.led,
    required this.timed,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final bool led, timed;

  static double heightOf(BuildContext context) =>
      displayOf(context).abreast ? 204 : 168;

  @override
  Widget build(BuildContext context) {
    final height = heightOf(context);
    final cover = CoverRef.of(book);
    final length = readingLength(context, book);
    final lent = loanStanding(context, book);
    final large = largeText(context);
    return ValueListenableBuilder(
      valueListenable: CoverFaces.of(session).watch(cover),
      builder: (context, face, _) {
        final width = math.min(
          pageRoom(context),
          math.max(
            SeatedCover.measure(face, height, null).width,
            large ? MediaQuery.textScalerOf(context).scale(17) * 6 : 0.0,
          ),
        );
        return SizedBox(
          width: width,
          child: CoverPress(
            session,
            book,
            [book.title, ?book.author, ?lent, ?length].join(', '),
            () => open(book),
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                SeatedCover(session, cover, height),
                gap(11),
                if (led) ...[
                  if (length != null)
                    text(
                      length,
                      PhoneText.body.size,
                      weight: FontWeight.w600,
                      tracking: -.4,
                      height: 1.15,
                    ),
                  _name(context, width, PhoneText.note, quiet(context)),
                ] else ...[
                  _name(context, width, PhoneText.second, null),
                  if (lent ?? book.author case final said?)
                    text(
                      said,
                      PhoneText.note.size,
                      lines: large || lent != null ? 2 : 1,
                      color: quiet(context),
                    ),
                  if (timed && length != null)
                    text(length, PhoneText.note.size, color: quiet(context)),
                ],
              ],
            ),
            radius: UiCorner.small,
          ),
        );
      },
    );
  }

  Widget _name(
    BuildContext context,
    double width,
    PhoneText size,
    Color? color,
  ) => WholeWords(
    book.title,
    size.size,
    room: width,
    lines: largeText(context) ? 4 : 2,
    tracking: -.2,
    color: color,
  );
}

class SeasonFeature extends StatelessWidget {
  const SeasonFeature(this.session, this.row, this.open, this.all, {super.key});
  final LibrarySession session;
  final BookRow row;
  final BookAction open;
  final VoidCallback all;

  @override
  Widget build(BuildContext context) {
    final title = homeTitle(context.words, 'season', row.title);
    final reason = homeWhy(context, row.reason);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: CoverTinted(
        session,
        CoverRef.of(row.books.first),
        (context, tint) => FrontPanel(
          [title, ?reason].join(', '),
          all,
          fill: tint,
          padding: const EdgeInsets.fromLTRB(20, 22, 20, 24),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(
                title,
                PhoneText.title.size,
                weight: FontWeight.w700,
                tracking: -.85,
                height: 1.1,
              ),
              if (reason case final why?) ...[
                gap(5),
                text(
                  why,
                  PhoneText.second.size,
                  color: quietOnTint(context),
                  tracking: -.2,
                ),
              ],
              gap(22),
              LayoutBuilder(
                builder: (context, box) {
                  final each = (box.maxWidth - 28) / 3;
                  return Row(
                    spacing: 14,
                    crossAxisAlignment: CrossAxisAlignment.end,
                    children: [
                      for (final book in row.books.take(3))
                        CoverPress(
                          key: ValueKey(book.id),
                          session,
                          book,
                          book.title,
                          () => open(book),
                          SeatedCover(
                            session,
                            CoverRef.of(book),
                            each * 1.5,
                            widest: each,
                          ),
                          radius: UiCorner.small,
                        ),
                    ],
                  );
                },
              ),
            ],
          ),
        ),
      ),
    );
  }
}
