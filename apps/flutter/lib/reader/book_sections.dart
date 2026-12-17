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
        spacing: 8,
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
                    decoration: pane(
                      fill: Tones.of(context).ink.withValues(
                        alpha: i == tab
                            ? .15
                            : tv
                            ? 0
                            : .06,
                      ),
                    ),
                    padding: EdgeInsets.symmetric(
                      horizontal: tv ? 24 : 14,
                      vertical: tv ? 11 : 7,
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      spacing: 6,
                      children: [
                        text(
                          name,
                          tv ? 26 : 15,
                          bold: i == tab,
                          color: i == tab || !tv ? white : muted,
                        ),
                        if (n != null) text('$n', tv ? 24 : 14, color: muted),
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

/// Match the shipping chapter window. Front matter still contributes to
/// the position in the book but doesn't get a chapter number.
class ChapterWindow {
  ChapterWindow(this.detail);
  final Details detail;
  List<Json> get visible {
    final list = detail.chapters;
    final at = list.indexWhere((s) => s['chapter'] == detail.book.chapter);
    return list.skip(math.max(0, at - 2)).toList();
  }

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
  const BookChapters(this.detail, this.inset, this.open, {super.key});
  final Details detail;
  final double inset;
  final ValueChanged<String> open;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final window = ChapterWindow(detail);
    final chapters = window.visible;
    if (chapters.isEmpty) {
      return Padding(
        padding: EdgeInsets.symmetric(horizontal: inset),
        child: text(
          context.words.libraryBookNoChapters,
          d.couch ? 24 : 15,
          color: muted,
        ),
      );
    }
    final fraction = window.fraction;
    Widget chapter(Json s) => _Chapter(detail, s, fraction, open);
    if (d.mobile) {
      return Padding(
        padding: EdgeInsets.symmetric(horizontal: inset),
        child: Column(children: chapters.map(chapter).toList()),
      );
    }
    final scale = MediaQuery.textScalerOf(context).scale(1).clamp(1.0, 3.0);
    return SizedBox(
      height: (d.couch ? 200 : 140) * scale,
      child: ListView.separated(
        scrollDirection: Axis.horizontal,
        padding: EdgeInsets.symmetric(horizontal: inset),
        itemCount: chapters.length,
        separatorBuilder: (_, _) => gap(d.couch ? 28 : 14),
        itemBuilder: (_, i) => SizedBox(
          width: (d.couch ? 360 : 180) * scale,
          child: chapter(chapters[i]),
        ),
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
    final read = n < (detail.book.chapter ?? 0);
    final done = section['completed'] == true;
    final name = w.libraryChapter(n);
    final duration = w.libraryMinutesShort(
      StyleScope.pace(context).section(section) ?? 0,
    );
    final count = w.libraryNoteCount(notes, notes);
    final ink = selected || read ? white : muted;
    final fill = Tones.of(context).ink.withValues(
      alpha: selected
          ? .13
          : d.mobile
          ? 0
          : read
          ? .065
          : .03,
    );
    final progress = LinearProgressIndicator(
      value: fraction,
      minHeight: tv ? 6 : 4,
      color: Tones.of(context).ink,
      backgroundColor: glass,
      borderRadius: BorderRadius.circular(6),
    );
    final check = WpGlyph(
      Icons.check,
      size: tv ? 26 : 16,
      color: Tones.of(context).resolve(ink),
      semanticLabel: w.libraryBookCompleted,
    );
    final body = d.mobile
        ? Container(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            constraints: const BoxConstraints(minHeight: 56),
            decoration: pane(radius: 12, fill: fill),
            child: LayoutBuilder(
              builder: (context, box) {
                final metrics = Wrap(
                  spacing: 14,
                  runSpacing: 8,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    if (notes > 0)
                      Row(
                        mainAxisSize: MainAxisSize.min,
                        spacing: 4,
                        children: [
                          WpGlyph(
                            Icons.edit_note,
                            size: 16,
                            color: Tones.of(context).secondary,
                          ),
                          text('$notes', 13, color: muted),
                        ],
                      ),
                    if (selected) SizedBox(width: 44, child: progress),
                    if (done) check,
                    text(duration, 13, color: muted),
                  ],
                );
                final title = text(name, 16, color: ink, bold: true);
                if (box.maxWidth <
                        272 * MediaQuery.textScalerOf(context).scale(1) ||
                    notes > 99) {
                  return Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 6,
                    children: [title, metrics],
                  );
                }
                return Row(
                  spacing: 14,
                  children: [
                    Expanded(child: title),
                    metrics,
                  ],
                );
              },
            ),
          )
        : Container(
            padding: EdgeInsets.all(tv ? 22 : 16),
            decoration: pane(radius: 14, fill: fill),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Row(
                  spacing: 6,
                  children: [
                    Expanded(
                      child: Align(
                        alignment: Alignment.centerLeft,
                        child: FittedBox(
                          fit: BoxFit.scaleDown,
                          child: text(
                            '$n',
                            tv ? 72 : 38,
                            bold: true,
                            color: ink,
                          ),
                        ),
                      ),
                    ),
                    if (notes > 0)
                      Flexible(
                        child: Container(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 8,
                            vertical: 3,
                          ),
                          decoration: pane(),
                          child: FittedBox(
                            fit: BoxFit.scaleDown,
                            child: text(count, tv ? 24 : 12, bold: true),
                          ),
                        ),
                      ),
                  ],
                ),
                Column(
                  spacing: tv ? 10 : 8,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      spacing: 6,
                      children: [
                        if (done) check,
                        Expanded(
                          child: text(
                            duration,
                            tv ? 24 : 13,
                            color: ink,
                            bold: true,
                            lines: 1,
                          ),
                        ),
                      ],
                    ),
                    if (selected) progress,
                  ],
                ),
              ],
            ),
          );
    final href = section['href'] as String?;
    if (!detail.canRead || href == null) return body;
    return Semantics(
      selected: selected,
      value: [
        if (notes > 0) count,
        if (done) w.libraryBookCompleted,
        duration,
      ].join(', '),
      child: Press(name, () => open(href), body, radius: 14),
    );
  }
}
