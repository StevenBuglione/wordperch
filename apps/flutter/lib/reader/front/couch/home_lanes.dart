import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/api/models.g.dart' show HomeHighlight;
import '../../../data/catalog.dart';
import '../../../domain/study_entry.dart' show withoutGaps;
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../chats/words.dart' show monthTitle;
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../cover_faces.dart';
import '../home_sections.dart';
import '../reading_length.dart';
import '../seated_cover.dart';
import 'hold_menu.dart';
import 'look.dart';

class SeriesLane extends StatelessWidget {
  const SeriesLane(this.session, this.all, this.open, this.facts, {super.key});
  final LibrarySession session;
  final List<CatalogBook> all;
  final BookAction open;
  final SeriesFacts facts;

  static const _wide = 842.0, _tall = 324.0;

  @override
  Widget build(BuildContext context) {
    final books = all.take(NextInSeries.most).toList();
    final title = context.words.libraryNextInYourSeries;
    return CouchBand(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          CouchHeading(title),
          CouchShelf(
            memory: 'series-next',
            count: books.length,
            width: _wide,
            height: _tall,
            name: (i) => '${books[i].title}, $title',
            open: (i) => open(books[i]),
            hold: (cell, i) => showHoldMenu(cell, session, books[i], open),
            cell: (context, i) => _card(context, books[i]),
          ),
        ],
      ),
    );
  }

  Widget _card(BuildContext context, CatalogBook book) => Lifted(
    radius: UiCorner.group,
    by: 1.035,
    child: CoverTinted(
      session,
      CoverRef.of(book),
      (context, tint) => Container(
        padding: const EdgeInsets.all(32),
        decoration: BoxDecoration(
          color: tint,
          borderRadius: BorderRadius.circular(UiCorner.group),
        ),
        child: Standing(
          false,
          child: Row(
            spacing: 34,
            children: [
              SeatedCover(session, CoverRef.of(book), 260, widest: 200),
              Expanded(
                child: FutureBuilder<Json?>(
                  key: ValueKey(book.id),
                  future: facts(book.id),
                  builder: (context, found) =>
                      _words(context, book, found.data),
                ),
              ),
            ],
          ),
        ),
      ),
    ),
  );

  Widget _words(BuildContext context, CatalogBook book, Json? series) {
    final quieter = Tones.of(context).coverCaption;
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (series?['name'] ?? book.series case final String name)
          text(name, CouchSize.note, color: quieter, lines: 1),
        gap(4),
        text(
          book.title,
          37,
          weight: FontWeight.w700,
          tracking: -.8,
          height: 1.14,
          lines: 2,
        ),
        gap(10),
        if (finishedBefore(context, series) ?? book.author case final line?)
          text(line, 26, lines: 2, height: 1.25),
        gap(8),
        text(
          nextStanding(context, book, series),
          CouchSize.note,
          color: quieter,
          lines: 1,
        ),
      ],
    );
  }
}

class QuoteLane extends StatelessWidget {
  const QuoteLane(this.mark, this.open, {super.key});
  final HomeHighlight mark;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final quote = '“${withoutGaps(mark.quote).trim()}”';
    final when = context.words.libraryMarkedIn(
      monthTitle(
        context,
        DateTime.fromMillisecondsSinceEpoch(mark.createdAt * 1000),
        DateTime.now(),
      ),
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge - 36),
      child: CouchBand(
        child: Press(
          [quote, mark.bookTitle, when].join(', '),
          open,
          Builder(
            builder: (context) => Container(
              constraints: const BoxConstraints(maxWidth: 1380),
              padding: const EdgeInsets.symmetric(horizontal: 36, vertical: 28),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(
                    quote,
                    quote.length > 170 ? 34 : 42,
                    book: true,
                    height: 1.28,
                    lines: 6,
                  ),
                  gap(18),
                  text(
                    mark.bookTitle,
                    CouchSize.title,
                    weight: FontWeight.w600,
                  ),
                  text(
                    when,
                    CouchSize.note,
                    color: Tones.of(context).secondary,
                  ),
                ],
              ),
            ),
          ),
          radius: UiCorner.group,
          grow: false,
        ),
      ),
    );
  }
}

class WeekLane extends StatelessWidget {
  const WeekLane(this.days, this.open, {super.key});
  final List<({DateTime day, int minutes})> days;
  final VoidCallback open;

  static const _tall = 110.0;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final all = days.fold(0, (sum, day) => sum + day.minutes);
    final total = spellMinutes(context, all) ?? '';
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge - 36),
      child: CouchBand(
        child: Press(
          '$total ${words.libraryReadThisWeek}',
          open,
          Builder(
            builder: (context) => Padding(
              padding: const EdgeInsets.symmetric(horizontal: 36, vertical: 26),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.end,
                spacing: 90,
                children: [
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(total, 46, weight: FontWeight.w700, tracking: -1),
                      text(
                        words.libraryReadThisWeek,
                        CouchSize.title,
                        color: Tones.of(context).secondary,
                      ),
                    ],
                  ),
                  _bars(context),
                ],
              ),
            ),
          ),
          radius: UiCorner.group,
          grow: false,
        ),
      ),
    );
  }

  Widget _bars(BuildContext context) {
    final ink = Tones.of(context).ink;
    final letters = MaterialLocalizations.of(context).narrowWeekdays;
    final most = days.fold(1, (m, day) => day.minutes > m ? day.minutes : m);
    return Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: 22,
      children: [
        for (final (i, day) in days.indexed)
          Column(
            spacing: 8,
            children: [
              Container(
                width: 26,
                height: day.minutes == 0
                    ? 5
                    : 10 + day.minutes / most * (_tall - 10),
                decoration: BoxDecoration(
                  color: ink.withValues(
                    alpha: i == days.length - 1 ? .95 : .36,
                  ),
                  borderRadius: BorderRadius.circular(UiCorner.small),
                ),
              ),
              text(letters[day.day.weekday % 7], CouchSize.note),
            ],
          ),
      ],
    );
  }
}
