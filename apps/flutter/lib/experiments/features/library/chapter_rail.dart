import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/rail.dart';
import '../../../ui/wp_glyph.dart';
import 'edition.dart';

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
      chapters: true,
      initial: selected,
      size: width,
      height: d.couch
          ? 202
          : d.split
          ? 115
          : 112,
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
      Align(
        alignment: Alignment.topCenter,
        child: Container(
          padding: EdgeInsets.all(d.couch ? 24 : 14),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(d.couch ? 18 : 12),
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [
                selected ? const Color(0x26f4c26b) : const Color(0x16f5f5f7),
                const Color(0x07f5f5f7),
              ],
            ),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              between([
                text(
                  '${e.kind} ${i + 1}',
                  d.couch ? 25 : 14,
                  height: 1.16,
                  weight: FontWeight.w500,
                  color: tint,
                ),
                if (selected || i < (e.current ?? 0))
                  WpGlyph(
                    selected
                        ? e.audio
                              ? Icons.graphic_eq
                              : Icons.bookmark_outline
                        : Icons.check_circle_outline,
                    size: d.couch ? 28 : 17,
                    color: tint,
                  ),
              ]),
              gap(d.couch ? 15 : 9),
              text(
                e.parts[i],
                d.couch
                    ? 35
                    : d.split
                    ? 22
                    : 19,
                height: 1.05,
                weight: FontWeight.w500,
                book: true,
                lines: 1,
              ),
              gap(d.couch ? 15 : 9),
              text(
                e.length(i),
                d.couch ? 24 : 14,
                height: 1.1,
                color: muted,
                lines: 1,
              ),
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
      ),
      radius: 12,
    );
  }
}
