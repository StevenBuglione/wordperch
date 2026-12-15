import 'package:flutter/material.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'covers.dart';
import 'edition.dart';
import 'rail.dart';

class ChapterRail extends StatelessWidget {
  const ChapterRail(this.d, this.e, this.select, {super.key});
  final Display d;
  final Edition e;
  final ValueChanged<int> select;
  @override
  Widget build(BuildContext context) {
    final count = d.wide
        ? 4
        : d.split
        ? 3
        : 2;
    final width = d.w < 500
        ? d.w * .62
        : (d.w - 2 * d.inset - 20 * (count - 1) - 6) / count;
    final selected = e.current ?? 0;
    return Rail(
      d,
      '${e.kind}s  ›',
      e.parts.length,
      (i, w) => _ChapterCard(d, e, i, () => select(i)),
      initial: selected,
      size: width,
      height: d.couch
          ? 202
          : d.split
          ? 136
          : 122,
      more: d.wide && e.current != null ? e.partLabel : null,
      open: () => contents(context),
    );
  }

  void contents(BuildContext context) => sheet(
    context,
    '${e.kind}s',
    Column(
      children: [
        for (final (i, title) in e.parts.indexed)
          option(
            context,
            '${i + 1}   $title',
            e.audio ? Icons.headphones : Icons.menu_book_outlined,
            () => select(i),
            selected: i == e.current,
          ),
      ],
    ),
  );
}

class _ChapterCard extends StatelessWidget {
  const _ChapterCard(this.d, this.e, this.i, this.select);
  final Display d;
  final Edition e;
  final int i;
  final VoidCallback select;
  @override
  Widget build(BuildContext context) {
    final selected = i == e.current;
    final tint = selected ? gold : muted;
    return Press(
      e.parts[i],
      select,
      Container(
        padding: EdgeInsets.all(d.couch ? 24 : 14),
        decoration: pane(radius: 12, fill: const Color(0x14ffffff)),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            between([
              text('${e.kind} ${i + 1}', d.meta * .82, color: tint),
              if (selected || i < (e.current ?? 0))
                Icon(
                  selected
                      ? e.audio
                            ? Icons.graphic_eq
                            : Icons.bookmark_outline
                      : Icons.check_circle_outline,
                  size: d.meta,
                  color: tint,
                ),
            ]),
            gap(6),
            text(e.parts[i], d.meta * 1.22, book: true, lines: 1),
            gap(7),
            text(e.length(i), d.meta * .78, color: muted, lines: 1),
            if (selected && i == 6) ...[
              gap(8),
              const LinearProgressIndicator(
                value: .6,
                minHeight: 2,
                color: gold,
                backgroundColor: glass,
              ),
            ],
          ],
        ),
      ),
      radius: 12,
    );
  }
}
