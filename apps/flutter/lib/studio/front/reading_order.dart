import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import 'about_sheet.dart';
import 'books.dart';
import 'cover_menu.dart';
import 'giant_rows.dart';
import 'groups.dart';
import 'jackets.dart';
import 'lives.dart';
import 'pieces.dart';

class ReadingOrder extends StatelessWidget {
  const ReadingOrder(this.series, {super.key});
  final FrontSeries series;

  String? _blurb(Volume volume) {
    final words = blurbs[volume.book?.title];
    return words == series.description?.$2 ? null : words;
  }

  static String? _length(Volume volume) {
    final standing = volume.book!.standing;
    return standing.isEmpty ? null : standing;
  }

  @override
  Widget build(BuildContext context) {
    final all = series.ordered;
    final now = series.next == null ? all.length : all.indexOf(series.next!);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final (i, volume) in all.indexed)
          _Step(
            volume,
            next: i == now,
            above: i == 0 ? null : all[i - 1].finished,
            below: i == all.length - 1 ? null : volume.finished,
            blurb: i == now ? _blurb(volume) : null,
            earlier: i > now ? all[i - 1].label : null,
          ),
        if (series.beside.isNotEmpty) ...[
          if (series.numbered) gap(34),
          Heading(series.numbered ? 'Also in this series' : 'Books'),
          for (final (i, volume) in series.beside.indexed)
            BookRowTile(
              volume.book!,
              note: _length(volume) ?? '',
              last: i == series.beside.length - 1,
              cover: 78,
            ),
        ],
      ],
    );
  }
}

class _Step extends StatelessWidget {
  const _Step(
    this.volume, {
    required this.next,
    this.above,
    this.below,
    this.blurb,
    this.earlier,
  });
  final String? blurb, earlier;
  final Volume volume;
  final bool next;
  final bool? above, below;

  @override
  Widget build(BuildContext context) {
    final height = switch (volume.book) {
      null => 62.0,
      _ when next => 158.0,
      _ => 104.0,
    };
    final row = Press(
      volume.book?.title ?? '${volume.label}, not on your shelf',
      () {},
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: pageEdge),
        child: IntrinsicHeight(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              SizedBox(
                width: 30,
                child: _Rail(volume, next: next, above: above, below: below),
              ),
              gap(16),
              Expanded(
                child: ConstrainedBox(
                  constraints: BoxConstraints(minHeight: height),
                  child: volume.book == null
                      ? _missing(context)
                      : _book(context, volume.book!),
                ),
              ),
            ],
          ),
        ),
      ),
      radius: 14,
      grow: false,
      onLongPress: switch (volume.book) {
        final book? => () => showCoverMenu(context, book, earlier: earlier),
        null => null,
      },
    );
    return switch (blurb) {
      final words? => Column(children: [row, _told(context, words)]),
      null => row,
    };
  }

  Widget _told(BuildContext context, String words) => Stack(
    children: [
      PositionedDirectional(
        start: pageEdge,
        top: 0,
        bottom: 0,
        width: 30,
        child: Column(children: [_Rail.thread(context, below)]),
      ),
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(
          pageEdge + 46,
          0,
          pageEdge,
          16,
        ),
        child: AboutText(
          words,
          size: 15,
          name: 'About ${volume.book!.title}',
          open: () =>
              showBlurb(context, volume.book!.title, words, book: volume.book),
        ),
      ),
    ],
  );

  Widget _missing(BuildContext context) => Align(
    alignment: AlignmentDirectional.centerStart,
    child: text('Not on your shelf', 15, color: quiet(context), tracking: -.2),
  );

  static String _standing(FrontBook book) => switch (book.state) {
    Shelved.finished => [
      ['Finished', ?book.finishedOn].join(' '),
      ?book.rating,
    ].join('  ·  '),
    _ => book.standing,
  };

  Widget _book(BuildContext context, FrontBook book) => BesideOrBelow(
    SizedBox(
      width: next ? 92 : 58,
      child: Align(
        alignment: AlignmentDirectional.centerStart,
        child: SeatedCover(book, next ? 134 : 84, widest: next ? 92 : 58),
      ),
    ),
    gap: giantText(context) ? 0 : 14,
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          WholeWords(
            book.title,
            next ? 20 : 17,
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
          if (_standing(book) case final line when line.isNotEmpty) ...[
            gap(3),
            text(line, 15, color: quiet(context), tracking: -.2),
          ],
          if (book.state == Shelved.reading) ...[
            gap(10),
            PlaceLine(book.percent),
          ],
        ],
      ),
    ),
  );
}

class _Rail extends StatelessWidget {
  const _Rail(this.volume, {required this.next, this.above, this.below});
  final Volume volume;
  final bool next;
  final bool? above, below;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Column(
      children: [
        thread(context, above),
        _dot(context, ink),
        thread(context, below),
      ],
    );
  }

  static Widget thread(BuildContext context, bool? walked) {
    final ink = Tones.of(context).ink;
    return Expanded(
      child: Center(
        child: Container(
          width: 2,
          color: switch (walked) {
            null => Colors.transparent,
            true => ink.withValues(alpha: .7),
            false => ink.withValues(alpha: .2),
          },
        ),
      ),
    );
  }

  Widget _dot(BuildContext context, Color ink) {
    final done = volume.book?.state == Shelved.finished;
    final gone = volume.book == null;
    final face = done
        ? Tones.of(context).canvas
        : ink.withValues(alpha: gone ? .5 : 1);
    return MediaQuery.withNoTextScaling(
      child: Container(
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
            ? WpGlyph(Icons.check, size: 15, color: face)
            : Text(
                '${volume.number}',
                style: type(13, weight: FontWeight.w600, color: face),
              ),
      ),
    );
  }
}
