import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../cover_press.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import '../wide/parts.dart';
import 'about_sheet.dart';
import 'book_words.dart';
import 'parts.dart';
import 'reading_length.dart';
import 'seated_cover.dart';
import 'series_order.dart';
import 'series_place.dart';

const _rail = 30.0;

class ReadingSteps extends StatelessWidget {
  const ReadingSteps(
    this.session,
    this.order,
    this.open, {
    this.nextSummary,
    this.tells = false,
    super.key,
  });
  final LibrarySession session;
  final SeriesOrder order;
  final BookAction open;
  final String? nextSummary;
  final bool tells;

  static const _least = 640.0;

  static bool roomToTell(BuildContext context, double width) =>
      width >= MediaQuery.textScalerOf(context).scale(_least);

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final all = order.ordered;
    final telling =
        tells && roomToTell(context, MediaQuery.sizeOf(context).width);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final (i, volume) in all.indexed)
          _Step(
            session,
            volume,
            open,
            next: volume == order.next,
            above: i == 0 ? null : all[i - 1].finished,
            below: i == all.length - 1 ? null : volume.finished,
            tells: telling,
            earlier: switch (volume.book) {
              final book? when !order.reached(book.id) =>
                order.next?.book?.title,
              _ => null,
            },
            summary:
                !telling &&
                    volume == order.next &&
                    volume.book?.id == order.nextId
                ? nextSummary?.trim()
                : null,
          ),
        if (order.beside.isNotEmpty) ...[
          if (order.numbered) gap(34),
          FrontHeading(
            order.numbered ? words.libraryAlsoInSeries : words.libraryBooks,
          ),
          for (final (i, volume) in order.beside.indexed)
            _Beside(
              session,
              volume.book!,
              open,
              last: i == order.beside.length - 1,
            ),
        ],
      ],
    );
  }
}

class _Step extends StatelessWidget {
  const _Step(
    this.session,
    this.volume,
    this.open, {
    required this.next,
    this.tells = false,
    this.earlier,
    this.above,
    this.below,
    this.summary,
  });
  final LibrarySession session;
  final SeriesVolume volume;
  final BookAction open;
  final bool next, tells;
  final bool? above, below;
  final String? summary, earlier;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final book = volume.book;
    final number = words.libraryVolume(volume.spoken);
    final row = Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: IntrinsicHeight(
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 16,
          children: [
            SizedBox(
              width: _rail,
              child: _Rail(volume, next: next, above: above, below: below),
            ),
            Expanded(
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  minHeight: switch (book) {
                    null => 62,
                    _ when next => 158,
                    _ => 104,
                  },
                ),
                child: book == null
                    ? _missing(context)
                    : _StepBook(session, volume, book, next: next),
              ),
            ),
          ],
        ),
      ),
    );
    if (book == null) {
      return Semantics(
        container: true,
        label: words.libraryVolumeAbsent(volume.spoken),
        excludeSemantics: true,
        child: row,
      );
    }
    final pressed = CoverPress(
      session,
      book,
      [number, book.title, ?stepStanding(context, book)].join(', '),
      () => open(book),
      row,
      radius: UiCorner.cell,
      grow: false,
    );
    if (tells) {
      return Row(
        spacing: 28,
        children: [
          Expanded(child: Measured(pressed)),
          Expanded(
            child: Padding(
              padding: const EdgeInsetsDirectional.only(end: UiEdge.page),
              child: BookWords(session, book, earlier: earlier),
            ),
          ),
        ],
      );
    }
    return switch (summary) {
      final told? when told.isNotEmpty => Column(
        children: [
          pressed,
          Semantics(container: true, child: _told(context, book, told)),
        ],
      ),
      _ => pressed,
    };
  }

  Widget _told(BuildContext context, CatalogBook book, String told) => Stack(
    children: [
      PositionedDirectional(
        start: UiEdge.page,
        top: 0,
        bottom: 0,
        width: _rail,
        child: Column(children: [_Thread(below)]),
      ),
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(
          UiEdge.page + _rail + 16,
          0,
          UiEdge.page,
          16,
        ),
        child: AboutText(
          told,
          size: PhoneText.second,
          name: context.words.readerAboutTitle(book.title),
          open: () => unawaited(
            showBlurb(context, book.title, told, session: session, book: book),
          ),
        ),
      ),
    ],
  );

  Widget _missing(BuildContext context) => Align(
    alignment: AlignmentDirectional.centerStart,
    child: SeriesPlace(
      volume,
      child: text(
        context.words.libraryNotOnShelf,
        PhoneText.second.size,
        color: quiet(context),
        tracking: -.2,
      ),
    ),
  );
}

class _StepBook extends StatelessWidget {
  const _StepBook(this.session, this.volume, this.book, {required this.next});
  final LibrarySession session;
  final SeriesVolume volume;
  final CatalogBook book;
  final bool next;

  @override
  Widget build(BuildContext context) {
    final widest = next ? 92.0 : 58.0;
    return BesideOrBelow(
      SizedBox(
        width: widest,
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: SeriesPlace(
            volume,
            child: linkedCover(
              context,
              book.id,
              SeatedCover(
                session,
                CoverRef.of(book),
                next ? 134 : 84,
                widest: widest,
              ),
            ),
          ),
        ),
      ),
      gap: giantText(context) ? 0 : 14,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 10),
        child: _StepWords(book, next: next),
      ),
    );
  }
}

class _StepWords extends StatelessWidget {
  const _StepWords(this.book, {required this.next});
  final CatalogBook book;
  final bool next;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      WholeWords(
        book.title,
        (next ? PhoneText.lead : PhoneText.body).size,
        room: pageRoom(
          context,
          giantText(context)
              ? 46
              : next
              ? 152
              : 118,
        ),
        weight: next ? FontWeight.w700 : FontWeight.w500,
        tracking: next ? -.5 : -.35,
        height: 1.18,
        lines: 3,
      ),
      if (stepStanding(context, book) case final line?) ...[
        gap(3),
        text(line, PhoneText.second.size, color: quiet(context), tracking: -.2),
      ],
      if (book.status == 'reading')
        if (book.share case final share?) ...[gap(10), PlaceLine(share)],
    ],
  );
}

class _Rail extends StatelessWidget {
  const _Rail(this.volume, {required this.next, this.above, this.below});
  final SeriesVolume volume;
  final bool next;
  final bool? above, below;

  @override
  Widget build(BuildContext context) =>
      Column(children: [_Thread(above), _dot(context), _Thread(below)]);

  Widget _dot(BuildContext context) {
    final ink = Tones.of(context).ink;
    final done = volume.finished;
    final gone = volume.book == null;
    return Container(
      width: 28,
      height: 28,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: done ? ink.withValues(alpha: .82) : null,
        border: done
            ? null
            : Border.all(
                width: next ? 2 : 1,
                color: next
                    ? readingGold(context)
                    : ink.withValues(alpha: gone ? .16 : .42),
              ),
      ),
      child: done
          ? WpGlyph(Icons.check, size: 15, color: Tones.of(context).canvas)
          : Padding(
              padding: const EdgeInsets.symmetric(horizontal: 3),
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: MediaQuery.withNoTextScaling(
                  child: text(
                    volume.spoken!,
                    PhoneText.note.size,
                    weight: FontWeight.w600,
                    color: ink.withValues(alpha: gone ? .5 : 1),
                  ),
                ),
              ),
            ),
    );
  }
}

class _Thread extends StatelessWidget {
  const _Thread(this.walked);
  final bool? walked;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Expanded(
      child: Center(
        child: SizedBox(
          width: 2,
          child: ColoredBox(
            color: switch (walked) {
              null => Colors.transparent,
              true => ink.withValues(alpha: .7),
              false => ink.withValues(alpha: .2),
            },
            child: const SizedBox.expand(),
          ),
        ),
      ),
    );
  }
}

class _Beside extends StatelessWidget {
  const _Beside(this.session, this.book, this.open, {required this.last});
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final bool last;

  @override
  Widget build(BuildContext context) {
    final note = placeStanding(context, book);
    return CoverPress(
      session,
      book,
      [book.title, ?note].join(', '),
      () => open(book),
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: BesideOrBelow(
          SizedBox(
            width: 60,
            height: 98,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: linkedCover(
                context,
                book.id,
                SeatedCover(session, CoverRef.of(book), 78, widest: 56),
              ),
            ),
          ),
          child: Container(
            constraints: const BoxConstraints(minHeight: 98),
            padding: const EdgeInsets.symmetric(vertical: 10),
            decoration: BoxDecoration(
              border: last ? null : Border(bottom: hairline(context)),
            ),
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WholeWords(
                  book.title,
                  PhoneText.body.size,
                  room: pageRoom(context, giantText(context) ? 0 : 72),
                  tracking: -.35,
                  lines: 3,
                ),
                if (note != null) ...[
                  gap(2),
                  text(
                    note,
                    PhoneText.second.size,
                    color: quiet(context),
                    tracking: -.2,
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}
