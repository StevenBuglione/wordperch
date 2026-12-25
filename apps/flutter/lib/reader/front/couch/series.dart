import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../parts.dart';
import '../reading_length.dart';
import '../series_order.dart';
import 'group_head.dart';
import 'group_page.dart';
import 'hold_menu.dart';
import 'look.dart';
import 'poster.dart';

class CouchSeries extends StatelessWidget {
  const CouchSeries(this.session, this.series, this.open, {super.key});
  final LibrarySession session;
  final CollectionDetail series;
  final BookAction open;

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

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final order = SeriesOrder.of(series);
    final next = order.next;
    final about = _about(words, order);
    final count = order.books.length;
    return GroupPage([
      SliverToBoxAdapter(
        child: GroupHead(
          series.name,
          facts: [
            if (series.author case final author? when author.isNotEmpty) author,
            words.libraryBooksInYourLibrary(count, grouped(context, count)),
          ].join(' \u00b7 '),
          about: about?.$2,
          aboutTitle: about?.$1,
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
              next: next,
              first: true,
            ),
          if (order.beside.isNotEmpty)
            VolumeLane(
              session,
              order.numbered ? words.couchMoreBooks : words.libraryBooks,
              order.beside,
              open,
              next: next,
              first: !order.numbered,
            ),
        ],
      ),
    ]);
  }
}

class VolumeLane extends StatelessWidget {
  const VolumeLane(
    this.session,
    this.title,
    this.volumes,
    this.open, {
    this.next,
    this.first = false,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final List<SeriesVolume> volumes;
  final BookAction open;
  final SeriesVolume? next;
  final bool first;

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
              first: first,
              start: switch (next) {
                final volume? => math.max(0, volumes.indexOf(volume)),
                null => 0,
              },
              width: size.width,
              height: size.height,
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
      final book? => Poster(
        session,
        CoverRef.of(book),
        size.width,
        says: [
          if (book.status != 'reading') ?over,
          ?placeStanding(context, book),
        ].join(' \u00b7 '),
      ),
      null => _Missing(volume.spoken ?? '', size),
    };
  }
}

class _Missing extends StatelessWidget {
  const _Missing(this.number, this.size);
  final String number;
  final Size size;

  @override
  Widget build(BuildContext context) => Lifted(
    radius: Poster.corner(size.width),
    by: 1.1,
    child: Container(
      width: size.width,
      height: size.height,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: Tones.of(context).ink.withValues(alpha: .05),
        borderRadius: BorderRadius.circular(Poster.corner(size.width)),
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
