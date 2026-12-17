import '../ui/rail.dart';
import '../ui/wp_glyph.dart';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/discovery.dart';
import '../kit.dart';
import 'book_overview.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';

class BookTabs extends StatelessWidget {
  const BookTabs(this.detail, this.tab, this.select, this.inset, {super.key});
  final Details detail;
  final int tab;
  final ValueChanged<int> select;
  final double inset;

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final w = context.words;
    final items = <(String, int?)>[
      (w.libraryBookChapters, detail.count),
      (w.libraryBookNotebook, detail.annotations),
      if (!tv)
        (w.libraryDetails, null)
      else if (detail.enrichments.isNotEmpty)
        (w.libraryBookGuide, detail.enrichments.length),
    ];
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      padding: EdgeInsets.symmetric(horizontal: inset),
      child: Row(
        spacing: tv ? 34 : 18,
        children: [
          for (final (i, (name, n)) in items.indexed)
            Semantics(
              selected: i == tab,
              value: n?.toString(),
              child: Press(
                name,
                () => select(i),
                Container(
                  constraints: BoxConstraints(minHeight: tv ? 56 : 44),
                  alignment: Alignment.center,
                  child: Container(
                    padding: const EdgeInsets.symmetric(vertical: 6),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      spacing: 6,
                      children: [
                        text(
                          name,
                          tv
                              ? 30
                              : i == tab
                              ? 21
                              : 16,
                          bold: i == tab,
                          color: i == tab ? white : muted,
                        ),
                        if (i == 1 && n != null && n > 0)
                          text('$n', tv ? 24 : 14, color: muted),
                        if (i == tab)
                          WpGlyph(
                            Icons.chevron_right,
                            size: tv ? 28 : 18,
                            color: muted,
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// The initial card is centered. Earlier chapters stay reachable.
class ChapterWindow {
  ChapterWindow(this.detail);
  final Details detail;
  List<Json> get visible => detail.chapters;
  int get initial => math.max(
    0,
    visible.indexWhere((s) => s['chapter'] == detail.book.chapter),
  );

  double get fraction {
    int before = 0, total = 0;
    int? length;
    for (final s in detail.sections) {
      final size = s['length'] as int? ?? 0;
      if (length == null &&
          s['chapter'] == detail.book.chapter &&
          s['chapter'] != null) {
        length = size;
        before = total;
      }
      total += size;
    }
    if (length == null || total == 0) return 0;
    return ((total * detail.book.percent / 100 - before) / math.max(1, length))
        .clamp(0, 1);
  }
}

class BookChapters extends StatelessWidget {
  const BookChapters(
    this.detail,
    this.inset,
    this.open, {
    this.heading,
    super.key,
  });
  final Details detail;
  final double inset;
  final ValueChanged<String> open;
  final Widget? heading;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final window = ChapterWindow(detail);
    final chapters = window.visible;
    if (chapters.isEmpty) {
      return Padding(
        padding: EdgeInsets.symmetric(horizontal: inset),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            ?heading,
            gap(14),
            text(
              context.words.libraryBookNoChapters,
              d.couch ? 24 : 15,
              color: muted,
            ),
          ],
        ),
      );
    }
    final scale = MediaQuery.textScalerOf(context).scale(1).clamp(1.0, 3.0);
    final count = d.wide
        ? 4
        : d.split
        ? 3
        : 2;
    final room = d.w - 2 * inset;
    final width = d.w < 500 ? d.w * .62 : (room - 20 * (count - 1) - 6) / count;
    final fraction = window.fraction;
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: inset),
      child: Rail(
        d,
        context.words.libraryBookChapters,
        chapters.length,
        (i, _) => _Chapter(detail, chapters[i], fraction, open),
        key: ValueKey(detail.book.id),
        initial: window.initial,
        heading: heading ?? const SizedBox.shrink(),
        size: (width * scale).clamp(140.0, math.max(140.0, room - 6)),
        height: (d.couch ? 202.0 : 120.0) * scale,
      ),
    );
  }
}

class _Chapter extends StatelessWidget {
  const _Chapter(this.detail, this.section, this.fraction, this.open);
  final Details detail;
  final Json section;
  final double fraction;
  final ValueChanged<String> open;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final w = context.words;
    final n = section['chapter'] as int;
    final notes = section['notes'] as int? ?? 0;
    final selected = detail.book.chapter == n;
    final done = section['completed'] == true;
    final name = w.libraryChapter(n);
    final title = (section['title'] as String?)?.trim();
    final minutes = StyleScope.pace(context).section(section);
    final duration = minutes == null ? null : w.libraryMinutesShort(minutes);
    final tint = selected ? gold : muted;
    final body = Container(
      padding: EdgeInsets.all(tv ? 24 : 14),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(tv ? 18 : 12),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            Tones.of(context)
                .resolve(selected ? gold : white)
                .withValues(alpha: selected ? .15 : .085),
            Tones.of(context).ink.withValues(alpha: .035),
          ],
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Row(
            children: [
              Expanded(
                child: text(
                  name,
                  tv ? 25 : 14,
                  lines: 1,
                  color: tint,
                  weight: FontWeight.w500,
                ),
              ),
              if (selected || done)
                WpGlyph(
                  selected
                      ? Icons.bookmark_outline
                      : Icons.check_circle_outline,
                  size: tv ? 28 : 17,
                  color: Tones.of(context).resolve(tint),
                ),
            ],
          ),
          if (title != null && title.isNotEmpty && title != name)
            text(title, tv ? 35 : 20, book: true, lines: 1, height: 1.05),
          Row(
            spacing: 6,
            children: [
              if (duration != null)
                Expanded(
                  child: text(duration, tv ? 24 : 14, lines: 1, color: muted),
                ),
              if (notes > 0) ...[
                WpGlyph(
                  Icons.edit_note,
                  size: tv ? 24 : 16,
                  color: Tones.of(context).secondary,
                ),
                Flexible(
                  child: text('$notes', tv ? 22 : 13, lines: 1, color: muted),
                ),
              ],
            ],
          ),
          if (selected)
            LinearProgressIndicator(
              value: fraction,
              minHeight: tv ? 4 : 2,
              color: Tones.of(context).resolve(gold),
              backgroundColor: glass,
            ),
        ],
      ),
    );
    final href = section['href'] as String?;
    if (!detail.canRead || href == null) return body;
    return Semantics(
      selected: selected,
      value: [
        if (notes > 0) w.libraryNoteCount(notes, notes),
        if (done) w.libraryBookCompleted,
        ?duration,
      ].join(', '),
      child: Press(name, () => open(href), body, radius: tv ? 18 : 12),
    );
  }
}
