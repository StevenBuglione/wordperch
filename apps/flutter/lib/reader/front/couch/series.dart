import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../collection_page.dart' show showGroup;
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../fact_strip.dart';
import '../reading_length.dart';
import '../seated_cover.dart';
import '../series_order.dart';
import 'covers.dart';
import 'group_head.dart';
import 'hold_menu.dart';
import 'lit.dart';
import 'look.dart';

class CouchSeries extends StatelessWidget {
  const CouchSeries(this.session, this.series, this.open, {super.key});
  final LibrarySession session;
  final CollectionDetail series;
  final BookAction open;

  String? _named(ReaderStrings words, SeriesOrder order, SeriesVolume next) {
    final number = next.spoken;
    if (next.reading) {
      return number == null ? null : words.libraryVolumeResume(number);
    }
    if (number == null) return null;
    return order.begun
        ? words.libraryVolumeContinue(number)
        : words.libraryVolumeStart(number);
  }

  (String, String)? _about(ReaderStrings words, SeriesOrder order) {
    final summary = series.summary?.trim() ?? '';
    if (summary.isEmpty) return null;
    if (series.summaryBook case final id? when !order.reached(id)) return null;
    final told = order.volumes
        .where((v) => v.book != null && v.book!.id == series.summaryBook)
        .firstOrNull;
    final subject = switch (told) {
      null => series.name,
      SeriesVolume(:final spoken?) => words.libraryVolume(spoken),
      SeriesVolume(:final book) => book!.title,
    };
    return (
      told == null ? series.name : words.readerAboutTitle(subject),
      summary,
    );
  }

  String? _line(ReaderStrings words, SeriesOrder order) {
    final next = order.next;
    if (next == null) {
      return order.books.isEmpty ? null : words.librarySeriesAllFinished;
    }
    if (order.skipped case final gone?) return words.libraryVolumeAbsent(gone);
    return order.numbered || next.reading ? null : words.librarySeriesNoOrder;
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final order = SeriesOrder.of(series);
    final next = order.next;
    final about = _about(words, order);
    return CouchPage(
      session,
      order.front.firstOrNull,
      Builder(
        builder: (context) => CouchScroll([
          SliverToBoxAdapter(
            child: GroupHead(
              series.name,
              picture: switch (order.front) {
                [] => null,
                final books => ExcludeSemantics(
                  child: CoverPile(
                    session,
                    [for (final book in books.take(3)) CoverRef.of(book)],
                    GroupHead.tall,
                    step: 40,
                  ),
                ),
              },
              facts: seriesFacts(context, series, order),
              about: about?.$2,
              aboutTitle: about?.$1,
              line: _line(words, order),
              actions: [
                if (next != null)
                  ReadBook(
                    session,
                    next.book!,
                    open,
                    label: _named(words, order, next),
                  ),
                if (series.author case final author? when author.isNotEmpty)
                  if (series.authorId case final id?)
                    CouchButton(
                      author,
                      Icons.person_outline,
                      () => unawaited(
                        showGroup(context, session, open, GroupType.author, id),
                      ),
                      first: next == null,
                    ),
              ],
            ),
          ),
          SliverList.list(
            children: [
              if (order.ordered.isNotEmpty)
                VolumeLane(
                  session,
                  words.libraryBooks,
                  order.ordered,
                  open,
                  start: next == null ? 0 : order.ordered.indexOf(next),
                ),
              if (order.beside.isNotEmpty)
                VolumeLane(
                  session,
                  order.numbered
                      ? words.libraryAlsoInSeries
                      : words.libraryBooks,
                  order.beside,
                  open,
                  start: next == null ? 0 : order.beside.indexOf(next),
                ),
            ],
          ),
        ]),
      ),
    );
  }
}

class VolumeLane extends StatelessWidget {
  const VolumeLane(
    this.session,
    this.title,
    this.volumes,
    this.open, {
    this.start = 0,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final List<SeriesVolume> volumes;
  final BookAction open;
  final int start;

  static String _said(BuildContext context, SeriesVolume volume) {
    final words = context.words;
    final number = volume.spoken;
    final book = volume.book;
    if (book == null) return words.libraryVolumeAbsent(number);
    return [
      if (number != null) words.libraryVolume(number),
      book.title,
      ?stepStanding(context, book),
    ].join(', ');
  }

  @override
  Widget build(BuildContext context) {
    final size = CouchSize.cover;
    final numbered = volumes.any((volume) => volume.spoken != null);
    return Padding(
      padding: const EdgeInsets.only(bottom: CouchSize.between),
      child: CouchBand(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            CouchHeading(title),
            CouchShelf(
              memory: ('volumes', title),
              count: volumes.length,
              start: start < 0 ? 0 : start,
              width: size.width,
              height: CoverCell.extent(
                context,
                size.height,
                over: numbered,
                shares: true,
              ),
              name: (i) => _said(context, volumes[i]),
              open: (i) {
                if (volumes[i].book case final book?) open(book);
              },
              hold: (cell, i) {
                if (volumes[i].book case final book?) {
                  unawaited(showHoldMenu(cell, session, book, open));
                }
              },
              cell: (context, i) => _cell(context, volumes[i], size),
            ),
          ],
        ),
      ),
    );
  }

  Widget _cell(BuildContext context, SeriesVolume volume, Size size) {
    final words = context.words;
    final over = switch (volume.spoken) {
      final number? => words.libraryVolume(number),
      null => null,
    };
    return switch (volume.book) {
      final book? => LightsPage(
        session,
        CoverRef.of(book),
        CoverCell(
          cover: SeatedCover(
            session,
            CoverRef.of(book),
            size.height,
            seat: size,
          ),
          height: size.height,
          title: book.title,
          over: over,
          note: stepStanding(context, book),
          share: book.status == 'reading' ? book.share : null,
        ),
      ),
      null => CoverCell(
        cover: _Missing(volume.spoken ?? '', size),
        height: size.height,
        title: words.libraryNotOnShelf,
        over: over,
      ),
    };
  }
}

class _Missing extends StatelessWidget {
  const _Missing(this.number, this.size);
  final String number;
  final Size size;

  @override
  Widget build(BuildContext context) => Lifted(
    child: Container(
      width: size.width,
      height: size.height,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: Tones.of(context).ink.withValues(alpha: .05),
        borderRadius: BorderRadius.circular(UiCorner.small),
        border: Border.all(
          width: 2,
          color: Tones.of(context).ink.withValues(alpha: .24),
        ),
      ),
      child: text(
        number,
        CouchSize.page,
        weight: FontWeight.w600,
        color: Tones.of(context).secondary,
      ),
    ),
  );
}
