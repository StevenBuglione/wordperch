import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import 'about_sheet.dart';
import 'books.dart';
import 'cover_menu.dart';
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
          gap(34),
          const Heading('Also in this series'),
          for (final (i, volume) in series.beside.indexed)
            BookRowTile(
              volume.book!,
              note: 'No number  ·  ${spell(volume.book!.minutes)}',
              last: i == series.beside.length - 1,
              cover: 78,
            ),
        ],
      ],
    );
  }
}

class LandingSlot extends InheritedWidget {
  const LandingSlot({
    required this.number,
    required this.spot,
    required this.opening,
    required this.landed,
    required super.child,
    super.key,
  });
  final num number;
  final Key spot;
  final Animation<double> opening;
  final bool landed;

  static LandingSlot? of(BuildContext context, Volume volume) {
    final slot = context.dependOnInheritedWidgetOfExactType<LandingSlot>();
    return slot != null && slot.number == volume.number ? slot : null;
  }

  @override
  bool updateShouldNotify(LandingSlot old) =>
      old.landed != landed || old.number != number;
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
                  constraints: BoxConstraints(
                    minHeight: LandingSlot.of(context, volume) == null
                        ? height
                        : 0,
                  ),
                  child: volume.book == null
                      ? _missing(context)
                      : _filling(context, volume.book!),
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

  Widget _filling(BuildContext context, FrontBook book) {
    final slot = LandingSlot.of(context, volume);
    if (slot == null) return _book(context, book);
    final cover = Visibility.maintain(
      visible: slot.landed,
      child: SeatedCover(book, 84, widest: 58, key: slot.spot),
    );
    return AnimatedBuilder(
      animation: slot.opening,
      builder: (context, _) {
        final t = slot.opening.value;
        return SizedBox(
          height: 62 + 42 * t,
          child: Stack(
            fit: StackFit.expand,
            children: [
              Opacity(
                opacity: (1 - t * 2.4).clamp(0, 1),
                child: _missing(context),
              ),
              OverflowBox(
                minHeight: 104,
                maxHeight: 104,
                child: _book(
                  context,
                  book,
                  cover: cover,
                  shown: ((t - .55) / .45).clamp(0, 1),
                ),
              ),
            ],
          ),
        );
      },
    );
  }

  Widget _book(
    BuildContext context,
    FrontBook book, {
    Widget? cover,
    double shown = 1,
  }) => Row(
    spacing: 14,
    children: [
      SizedBox(
        width: next ? 92 : 58,
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child:
              cover ??
              SeatedCover(book, next ? 134 : 84, widest: next ? 92 : 58),
        ),
      ),
      Expanded(
        child: Opacity(
          opacity: shown,
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(
                  book.title,
                  next ? 20 : 17,
                  weight: next ? FontWeight.w700 : FontWeight.w500,
                  tracking: next ? -.5 : -.35,
                  height: 1.18,
                  lines: 3,
                ),
                gap(3),
                text(
                  switch (book.state) {
                    Shelved.finished => [
                      'Finished${switch (book.finishedOn) {
                        final day? => ' $day',
                        null => '',
                      }}',
                      ?book.rating,
                    ].join('  ·  '),
                    Shelved.reading =>
                      '${spell(book.left ?? book.minutes)} left',
                    Shelved.unread => spell(book.minutes),
                  },
                  15,
                  color: quiet(context),
                  tracking: -.2,
                ),
                if (book.state == Shelved.reading) ...[
                  gap(10),
                  PlaceLine(book.percent),
                ],
              ],
            ),
          ),
        ),
      ),
    ],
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
    final slot = LandingSlot.of(context, volume);
    final gone = volume.book == null || slot?.landed == false;
    final face = done
        ? Tones.of(context).canvas
        : ink.withValues(alpha: gone ? .5 : 1);
    return MediaQuery.withNoTextScaling(
      child: AnimatedContainer(
        duration: slot == null ? Duration.zero : motion(context, 420),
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
