import 'package:material_ui/material_ui.dart';

import '../../../data/api/models.g.dart' show HomeHighlight;
import '../../../data/catalog.dart';
import '../../../domain/evening.dart';
import '../../../domain/quotation.dart';
import '../../../kit.dart';
import '../../chapter_name.dart' show namedChapter;
import '../../chats/words.dart' show monthTitle;
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../parts.dart' show quiet;
import '../reading_length.dart';
import '../seated_cover.dart';
import 'last_stop.dart';
import 'moment_card.dart';

const _under = Color(0xe0ffffff);

class StoppedHere extends StatelessWidget {
  const StoppedHere(
    this.session,
    this.book,
    this.stop, {
    required this.open,
    required this.hold,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final LastStop stop;
  final VoidCallback open;
  final void Function(BuildContext card) hold;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: stop,
    builder: (context, _) {
      final said = stop.at?.story.lastLines;
      final lines = linesRead(said?.words ?? '');
      return lines.isEmpty
          ? const SizedBox.shrink()
          : _card(context, lines, _place(context.words, said?.chapter));
    },
  );

  String? _place(ReaderStrings words, int? chapter) {
    if (chapter == null) return null;
    final here = stop.at?.stopped?.chapter;
    return here != null && chapter < here
        ? words.couchEndOfChapter('$chapter')
        : (chapter == book.chapter
                  ? namedChapter(words, book.chapterSaid, book.chapterTitle)
                  : null) ??
              words.liveChapter('$chapter');
  }

  Widget _card(BuildContext context, String lines, String? place) {
    final words = context.words;
    final cover = CoverRef.of(book);
    final from = [book.title, ?place];
    return MomentCard(
      session,
      words.couchStoppedRow,
      book: cover,
      says: [words.couchStoppedRow, lines, ...from].join(', '),
      open: open,
      hold: hold,
      least: 330,
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(44, 40, 70, 40),
        child: Row(
          spacing: 44,
          children: [
            SeatedCover(session, cover, 250, widest: 220),
            Expanded(
              child: SaidByBook(lines, lines.length > 260 ? 34 : 40, from),
            ),
          ],
        ),
      ),
    );
  }
}

class MarkedQuote extends StatelessWidget {
  const MarkedQuote(
    this.session,
    this.mark,
    this.cover,
    this.open, {
    super.key,
  });
  final LibrarySession session;
  final HomeHighlight mark;
  final CoverRef cover;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final quote = inQuotes(mark.quote.replaceAll(RegExp(r'\s+'), ' ').trim());
    final from = [
      mark.bookTitle,
      words.libraryMarkedIn(
        monthTitle(
          context,
          DateTime.fromMillisecondsSinceEpoch(mark.createdAt * 1000),
          DateTime.now(),
        ),
      ),
    ];
    return MomentCard(
      session,
      words.couchHighlights,
      book: cover,
      says: [quote, ...from].join(', '),
      open: open,
      least: 300,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 70, vertical: 50),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          mainAxisSize: MainAxisSize.min,
          children: [
            SizedBox(
              width: double.infinity,
              child: SaidByBook(quote, switch (quote.length) {
                <= 130 => 50,
                <= 300 => 42,
                _ => 34,
              }, from),
            ),
          ],
        ),
      ),
    );
  }
}

class SaidByBook extends StatelessWidget {
  const SaidByBook(this.line, this.size, this.from, {super.key});
  final String line;
  final double size;
  final List<String> from;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 20,
    children: [
      text(
        line,
        size,
        book: true,
        height: 1.3,
        tracking: -.3,
        color: Colors.white,
        lines: 7,
      ),
      text(
        from.join(' · '),
        25,
        weight: FontWeight.w600,
        tracking: -.2,
        color: _under,
        lines: 1,
      ),
    ],
  );
}

class YourWeek extends StatelessWidget {
  const YourWeek(this.session, this.days, this.open, {super.key});
  final LibrarySession session;
  final List<({DateTime day, int minutes})> days;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final all = days.fold(0, (sum, day) => sum + day.minutes);
    if (all == 0) return const SizedBox.shrink();
    final total = spellMinutes(context, all) ?? '';
    return MomentCard(
      session,
      words.couchYourWeek,
      says: '$total ${words.libraryReadThisWeek}',
      open: open,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 70, vertical: 34),
        child: Row(
          spacing: 60,
          children: [
            Expanded(
              child: text(
                total,
                76,
                weight: FontWeight.w700,
                tracking: -2.4,
                height: 1.1,
                lines: 2,
              ),
            ),
            _WeekBars(days),
          ],
        ),
      ),
    );
  }
}

class _WeekBars extends StatelessWidget {
  const _WeekBars(this.days);
  final List<({DateTime day, int minutes})> days;

  static const _tall = 130.0;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final letters = MaterialLocalizations.of(context).narrowWeekdays;
    final most = days.fold(1, (m, day) => day.minutes > m ? day.minutes : m);
    return Row(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: 42,
      children: [
        for (final (i, (:day, :minutes)) in days.indexed)
          Column(
            mainAxisSize: MainAxisSize.min,
            spacing: 12,
            children: [
              Container(
                width: 54,
                height: minutes == 0 ? 8 : 14 + minutes / most * (_tall - 14),
                decoration: BoxDecoration(
                  color: ink.withValues(
                    alpha: minutes == 0
                        ? .16
                        : i == days.length - 1
                        ? 1
                        : .38,
                  ),
                  borderRadius: BorderRadius.circular(minutes == 0 ? 4 : 12),
                ),
              ),
              text(
                letters[day.weekday % 7],
                25,
                weight: FontWeight.w600,
                color: i == days.length - 1 ? ink : quiet(context),
                lines: 1,
              ),
            ],
          ),
      ],
    );
  }
}
