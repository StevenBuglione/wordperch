import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/discovery.dart';
import '../domain/book_outline.dart';
import '../domain/chapter_list.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'book_overview.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'device_style.dart';
import 'front/parts.dart' show readingGold;
import 'i18n/language.dart';

class BookTabs extends StatelessWidget {
  const BookTabs(this.detail, this.tab, this.select, this.inset, {super.key});
  final Details detail;
  final int tab;
  final ValueChanged<int> select;
  final double inset;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final w = context.words;
    if (d.mobile && !d.short && tab == 0) {
      return _PhoneChapterHeading(
        detail.annotations,
        detail.count,
        detail.book.recorded ? null : () => select(1),
      );
    }
    final items = <(String, int?)>[
      (w.libraryBookChapters, detail.count),
      if (!detail.book.recorded)
        (
          d.readerChrome ? w.notesKindNotes : w.libraryBookNotebook,
          detail.annotations,
        ),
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
                              ? (d.readerChrome && !d.short)
                                    ? 22
                                    : 20
                              : (d.readerChrome && !d.short)
                              ? 17
                              : onPhone(context, 17, 16),
                          tracking: d.readerChrome && !d.short ? -.5 : 0,
                          bold: i == tab,
                          color: i == tab ? white : muted,
                        ),
                        if (i == 1 && n != null && n > 0)
                          text(
                            '$n',
                            tv ? 24 : 14,
                            color: muted,
                            phone: PhoneText.second,
                          ),
                        if (i == tab && !d.mobile && !d.sidePanels)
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

class _PhoneChapterHeading extends StatelessWidget {
  const _PhoneChapterHeading(this.notes, this.count, this.open);
  final int notes;
  final int? count;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SizedBox(
      width: double.infinity,
      child: Wrap(
        alignment: WrapAlignment.spaceBetween,
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: 12,
        children: [
          Semantics(
            header: true,
            value: count?.toString(),
            child: Press(
              w.libraryBookChapters,
              () => Scrollable.ensureVisible(
                context,
                alignment: .11,
                duration: motion(context, 320),
                curve: curve,
              ),
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44),
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  widthFactor: 1,
                  child: text(
                    w.libraryBookChapters,
                    25,
                    bold: true,
                    tracking: -.6,
                    phone: PhoneText.heading,
                  ),
                ),
              ),
              grow: false,
            ),
          ),
          if (open case final open?)
            Semantics(
              value: notes.toString(),
              child: Press(
                w.notesKindNotes,
                open,
                ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 44),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 4,
                    children: [
                      Flexible(
                        child: text(
                          w.notesKindNotes,
                          17,
                          tracking: -.3,
                          color: Tones.of(context).coverCaption,
                        ),
                      ),
                      if (notes > 0)
                        Flexible(
                          child: text(
                            '$notes',
                            16,
                            lines: 1,
                            color: muted,
                            phone: PhoneText.second,
                          ),
                        ),
                      WpGlyph(
                        Icons.chevron_right,
                        size: 18,
                        color: Tones.of(context).secondary,
                      ),
                    ],
                  ),
                ),
                grow: false,
              ),
            ),
        ],
      ),
    );
  }
}

class PhoneChapters extends StatelessWidget {
  const PhoneChapters(
    this.detail,
    this.open, {
    required this.heading,
    required this.preparing,
    required this.whole,
    required this.showWhole,
    super.key,
  });
  final Details detail;
  final ValueChanged<String> open;
  final Widget heading;
  final bool preparing, whole;
  final VoidCallback showWhole;

  @override
  Widget build(BuildContext context) {
    final window = ChapterWindow(detail);
    final chapters = window.visible;
    final fraction = window.fraction;
    final tucked = whole ? 0 : window.tucked;
    return SliverPadding(
      padding: const EdgeInsets.symmetric(horizontal: 20),
      sliver: SliverMainAxisGroup(
        slivers: [
          SliverToBoxAdapter(child: heading),
          if (chapters.isEmpty)
            SliverToBoxAdapter(
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 14),
                child: preparing
                    ? const Center(child: CircularProgressIndicator.adaptive())
                    : text(
                        context.words.libraryBookNoChapters,
                        16,
                        height: 1.36,
                        color: Tones.of(context).coverCaption,
                        phone: PhoneText.body,
                      ),
              ),
            ),
          if (tucked > 0)
            SliverToBoxAdapter(child: _EarlierChapters(tucked, showWhole)),
          SliverList.builder(
            itemCount: chapters.length - tucked,
            itemBuilder: (_, i) => _Chapter(detail, tucked + i, fraction, open),
          ),
        ],
      ),
    );
  }
}

class _EarlierChapters extends StatelessWidget {
  const _EarlierChapters(this.count, this.show);
  final int count;
  final VoidCallback show;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final label = context.words.libraryBookEarlierChapters(count, count);
    return Press(
      label,
      show,
      Container(
        constraints: const BoxConstraints(minHeight: 54),
        padding: const EdgeInsets.symmetric(vertical: 8),
        decoration: BoxDecoration(
          border: Border(
            bottom: BorderSide(
              color: tones.ink.withValues(alpha: .18),
              width: .8,
            ),
          ),
        ),
        child: Row(
          spacing: 10,
          children: [
            Expanded(child: text(label, 17, color: tones.coverCaption)),
            WpGlyph(Icons.expand_more, size: 20, color: tones.secondary),
          ],
        ),
      ),
      radius: 12,
      grow: false,
    );
  }
}

class ChapterWindow {
  ChapterWindow(this.detail);
  final Details detail;
  List<Json> get visible => detail.chapters;
  int get initial => math.max(0, detail.current);

  int get tucked => chaptersTuckedAway(
    current: detail.current,
    count: visible.length,
    finished: detail.book.percent >= 100,
  );

  double get fraction {
    if (detail.printed != null) return detail.currentShare;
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
    this.preparing = false,
    super.key,
  });
  final Details detail;
  final double inset;
  final bool preparing;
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
            if (preparing)
              const Center(child: CircularProgressIndicator.adaptive())
            else
              text(
                context.words.libraryBookNoChapters,
                d.couch ? 24 : 15,
                color: muted,
              ),
          ],
        ),
      );
    }
    final scale = MediaQuery.textScalerOf(context).scale(1);
    final extent = (d.couch ? 92.0 : 67.0) * scale.clamp(1.0, 4.0);
    final rows = (d.h * .48 / extent).floor().clamp(2, 8);
    final fraction = window.fraction;
    Widget row(int i) => _Chapter(detail, i, fraction, open);
    final limit = math.min(chapters.length, rows);
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: inset),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (heading != null)
            Align(
              alignment: d.couch
                  ? Alignment.center
                  : AlignmentDirectional.centerStart,
              child: heading,
            ),
          if (chapters.length <= rows)
            for (int i = 0; i < chapters.length; i++) row(i)
          else
            SizedBox(
              height: extent * limit,
              child: _ChapterIndex(
                key: ValueKey((detail.book.id, extent, limit)),
                first: (window.initial - rows ~/ 2).clamp(
                  0,
                  chapters.length - limit,
                ),
                extent: extent,
                count: chapters.length,
                row: row,
              ),
            ),
        ],
      ),
    );
  }
}

class _ChapterIndex extends StatefulWidget {
  const _ChapterIndex({
    super.key,
    required this.first,
    required this.extent,
    required this.count,
    required this.row,
  });
  final int first, count;
  final double extent;
  final Widget Function(int) row;
  @override
  State<_ChapterIndex> createState() => _ChapterList();
}

class _ChapterList extends State<_ChapterIndex> {
  late final controller = ScrollController(
    initialScrollOffset: widget.first * widget.extent,
  );
  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListView.builder(
    controller: controller,
    padding: EdgeInsets.zero,
    itemExtent: widget.extent,
    itemCount: widget.count,
    itemBuilder: (_, i) => widget.row(i),
  );
}

class _Chapter extends StatelessWidget {
  const _Chapter(this.detail, this.at, this.fraction, this.open);
  final Details detail;
  final int at;
  final double fraction;
  final ValueChanged<String> open;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final w = context.words;
    final section = detail.chapters[at];
    final n = section['chapter'] as int?;
    final notes = section['notes'] as int? ?? 0;
    final phone = d.mobile && !d.short;
    final wraps = phone && n == null;
    final selected = detail.current == at;
    final done = section['completed'] == true;
    final own = switch ((section['title'] as String?)?.trim()) {
      final said? when said.isNotEmpty => said,
      _ => sectionBeginning(w, section),
    };
    final name = n == null
        ? own ?? w.readerPagePlace(at + 1, detail.chapters.length)
        : w.libraryChapter(n);
    final title = n != null && own != null && onlyItsNumber(own, n)
        ? name
        : own;
    final minutes = StyleScope.pace(context).section(section);
    final silent = section['unheard'] == true;
    final duration = silent
        ? w.libraryChapterUnheard
        : minutes == null
        ? null
        : w.libraryMinutesShort(minutes);
    final tint = selected
        ? GlassSurface.selection(context)
        : Tones.of(context).ink;
    final meta = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 6,
      children: [
        if (notes > 0) ...[
          WpGlyph(Icons.edit_note, size: tv ? 24 : 16, color: muted),
          text('$notes', tv ? 22 : 13, color: muted),
        ],
        if (phone && done)
          WpGlyph(
            Icons.check_circle_outline,
            size: 18,
            color: Tones.of(context).secondary,
          ),
        if (duration != null)
          text(
            duration,
            tv
                ? 24
                : phone
                ? 15
                : 14,
            color: phone ? Tones.of(context).secondary : muted,
          ),
        if (!phone && (done || selected))
          WpGlyph(
            done ? Icons.check_circle_outline : Icons.bookmark_outline,
            size: tv ? 26 : 18,
            color: tint,
          ),
      ],
    );
    final body = Container(
      constraints: BoxConstraints(minHeight: tv ? 84 : 54),
      padding: EdgeInsets.symmetric(
        horizontal: tv
            ? 10
            : phone
            ? 0
            : 3,
        vertical: tv ? 12 : 8,
      ),
      decoration: BoxDecoration(
        border: phone
            ? Border(
                bottom: BorderSide(
                  color: Tones.of(context).ink.withValues(alpha: .18),
                  width: .8,
                ),
              )
            : Border(
                top: BorderSide(
                  width: .65,
                  color: Tones.of(context).ink.withValues(alpha: .16),
                ),
              ),
      ),
      child: LayoutBuilder(
        builder: (context, box) {
          final stacked =
              box.maxWidth / MediaQuery.textScalerOf(context).scale(1) < 240;
          final subtitle = title != null && title.isNotEmpty && title != name;
          final inline =
              phone &&
              !stacked &&
              !silent &&
              !done &&
              notes == 0 &&
              subtitle &&
              box.maxWidth / MediaQuery.textScalerOf(context).scale(1) > 325 &&
              title.length < 18;
          return Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Row(
                spacing: 12,
                children: [
                  Expanded(
                    flex: inline ? 3 : 2,
                    child: inline
                        ? Row(
                            children: [
                              Flexible(
                                child: text(
                                  name,
                                  17,
                                  color: tint,
                                  bold: selected,
                                  lines: 1,
                                ),
                              ),
                              gap(9),
                              Flexible(
                                child: text(
                                  title,
                                  16,
                                  tracking: -.3,
                                  lines: 1,
                                  color: muted,
                                  phone: PhoneText.second,
                                ),
                              ),
                            ],
                          )
                        : text(
                            name,
                            tv ? 28 : 17,
                            color: tint,
                            bold: selected,
                            lines: wraps ? 2 : 1,
                          ),
                  ),
                  if (!stacked && wraps)
                    meta
                  else if (!stacked)
                    Flexible(
                      flex: inline ? 1 : 2,
                      child: Align(
                        alignment: AlignmentDirectional.centerEnd,
                        child: FittedBox(fit: BoxFit.scaleDown, child: meta),
                      ),
                    ),
                ],
              ),
              if (subtitle && !inline)
                text(
                  title,
                  tv ? 22 : 14,
                  lines: 1,
                  color: muted,
                  phone: PhoneText.note,
                ),
              if (stacked) ...[
                gap(4),
                FittedBox(fit: BoxFit.scaleDown, child: meta),
              ],
              if (selected && fraction > 0) ...[
                gap(4),
                LinearProgressIndicator(
                  value: fraction,
                  minHeight: 2,
                  color: tv ? tint : readingGold(context),
                  backgroundColor: glass,
                ),
              ],
            ],
          );
        },
      ),
    );
    final href = section['href'] as String?;
    if (!detail.opens || href == null) return body;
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
