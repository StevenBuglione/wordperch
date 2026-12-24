import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import 'books.dart';
import 'groups.dart';
import 'jackets.dart';
import 'pieces.dart';

class ReadingOrder extends StatelessWidget {
  const ReadingOrder(this.series, {super.key});
  final FrontSeries series;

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

class _Step extends StatelessWidget {
  const _Step(this.volume, {required this.next, this.above, this.below});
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
    return Press(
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
    );
  }

  Widget _missing(BuildContext context) => Align(
    alignment: AlignmentDirectional.centerStart,
    child: text('Not on your shelf', 15, color: quiet(context), tracking: -.2),
  );

  Widget _book(BuildContext context, FrontBook book) => Row(
    spacing: 14,
    children: [
      SizedBox(
        width: next ? 92 : 58,
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: SeatedCover(book, next ? 134 : 84, widest: next ? 92 : 58),
        ),
      ),
      Expanded(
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
                  Shelved.finished => 'Finished',
                  Shelved.reading => '${spell(book.left ?? book.minutes)} left',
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
    Widget thread(bool? walked) => Expanded(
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
    return Column(children: [thread(above), _dot(context, ink), thread(below)]);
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
