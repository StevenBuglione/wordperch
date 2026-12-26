import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/reader_segments.dart';
import '../ui/reader_sheet.dart';
import '../ui/wp_glyph.dart';
import 'chapter_name.dart';
import 'i18n/language.dart';
import 'page_toned.dart';
import 'place_store.dart';
import 'plugins/views.dart';
import 'reading_session.dart';

Future<(int, int)?> showReadingIndex(
  BuildContext context,
  ReadingSession r,
  Places places, {
  required bool offline,
  required bool saved,
}) => showReaderSheet<(int, int)>(
  context: context,
  backgroundColor: Colors.transparent,
  barrierColor: const Color(0x52000000),
  constraints: BoxConstraints(
    maxWidth: displayOf(context).portraitTablet ? 650 : 760,
  ),

  builder: (_) => PageToned(
    r,
    child: ReadingIndex(r, places, offline: offline, saved: saved),
  ),
);

class ReadingIndex extends StatefulWidget {
  const ReadingIndex(
    this.reader,
    this.places, {
    required this.offline,
    required this.saved,
    this.onSelect,
    super.key,
  });
  final ReadingSession reader;
  final Places places;
  final bool offline, saved;
  final ValueChanged<(int, int)?>? onSelect;

  @override
  State<ReadingIndex> createState() => _ReadingIndexState();
}

class _ReadingIndexState extends State<ReadingIndex> {
  late bool saved = widget.saved;
  final inlineScroll = ScrollController();

  @override
  void dispose() {
    inlineScroll.dispose();
    super.dispose();
  }

  void select((int, int)? destination) {
    final callback = widget.onSelect;
    if (callback == null) {
      Navigator.pop(context, destination);
    } else {
      callback(destination);
    }
  }

  double? chapterOffset, markOffset;

  void switchTo(bool next, ScrollController scroll, double extent) {
    if (scroll.hasClients) {
      if (saved) {
        markOffset = scroll.offset;
      } else {
        chapterOffset = scroll.offset;
      }
    }
    setState(() => saved = next);
    restore(scroll, extent);
  }

  void restore(ScrollController scroll, double extent) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !scroll.hasClients) return;
      final pos = scroll.position;
      final target = saved
          ? markOffset ?? 0.0
          : chapterOffset ??
                (widget.reader.section + .5) * extent -
                    pos.viewportDimension / 2;
      scroll.jumpTo(target.clamp(0.0, pos.maxScrollExtent));
    });
  }

  bool opened = false;
  @override
  Widget build(BuildContext context) {
    final r = widget.reader;
    final words = context.words;
    final tones = Tones.of(context);
    final scale = MediaQuery.textScalerOf(context).scale(17);
    final rowHeight = math.max(54.0, scale * 1.35 + 24);
    final d = displayOf(context);
    final short = d.h < 540;
    final tall = short || scale > 22 || r.edition.chapters.length > 6;
    final natural =
        (180 +
            rowHeight * r.edition.chapters.length +
            MediaQuery.paddingOf(context).bottom) /
        d.h;
    final portrait = d.portraitTablet && !short;
    final start = portrait
        ? natural.clamp(.32, .89)
        : tall
        ? .98
        : .62;
    Widget entries(ScrollController scroll) {
      if (!opened) {
        opened = true;
        restore(scroll, rowHeight);
      }
      return Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(18, 10, 18, 8),
            child: ReaderSegments<bool>(
              values: {
                false: words.libraryBookChapters,
                true: words.readerBookmarks,
              },
              selected: saved,
              choose: (next) => switchTo(next, scroll, rowHeight),
            ),
          ),
          Expanded(
            child: ListenableBuilder(
              listenable: Listenable.merge([r, widget.places]),
              builder: (context, _) => CustomScrollView(
                controller: scroll,
                physics: const AlwaysScrollableScrollPhysics(),
                slivers: [
                  if (saved)
                    _Bookmarks(widget.places, r, select)
                  else
                    _Chapters(r, rowHeight, select),
                  if (!widget.offline)
                    SliverToBoxAdapter(
                      child: PluginSurface(
                        PluginViews(
                          widget.places.store.api,
                          PluginSlot.reader,
                          book: widget.places.store.book,
                          href: r.href,
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ],
      );
    }

    if (widget.onSelect != null) {
      return Column(
        children: [
          Padding(
            padding: const EdgeInsetsDirectional.only(start: 20, end: 12),
            child: Row(
              children: [
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      words.readerContents,
                      25,
                      weight: FontWeight.w700,
                      tracking: -.6,
                      lines: 2,
                      phone: PhoneText.heading,
                    ),
                  ),
                ),
                circle(words.commonClose, Icons.close, () => select(null)),
              ],
            ),
          ),
          Expanded(child: entries(inlineScroll)),
        ],
      );
    }
    return DraggableScrollableSheet(
      expand: false,
      snap: true,
      snapSizes: start < .98 ? [start] : null,
      minChildSize: portrait
          ? .24
          : short
          ? .72
          : .42,
      initialChildSize: start,
      maxChildSize: .98,
      builder: (context, scroll) {
        final close = circle(
          words.commonClose,
          Icons.close,
          () => select(null),
          size: portrait ? 48 : 44,
        );
        return Material(
          color: tones.raised,
          borderRadius: const BorderRadius.vertical(top: Radius.circular(32)),
          clipBehavior: Clip.antiAlias,
          child: SafeArea(
            top: false,
            child: Column(
              children: [
                const SheetGrip(),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 10),
                  child: Row(
                    children: [
                      if (d.mobile) const SizedBox(width: 44) else close,
                      Expanded(
                        child: Semantics(
                          header: true,
                          child: Column(
                            children: [
                              text(
                                r.edition.title,
                                17,
                                bold: true,
                                lines: 1,
                                align: TextAlign.center,
                              ),
                              text(
                                chapterLine(words, r) ??
                                    words.readerOpeningPages,
                                14,
                                color: tones.secondary,
                                lines: 1,
                                phone: PhoneText.note,
                              ),
                            ],
                          ),
                        ),
                      ),
                      if (d.mobile)
                        close
                      else
                        SizedBox(width: portrait ? 48 : 44),
                    ],
                  ),
                ),
                Expanded(child: entries(scroll)),
              ],
            ),
          ),
        );
      },
    );
  }
}

class _Chapters extends StatelessWidget {
  const _Chapters(this.reader, this.extent, this.select);
  final ValueChanged<(int, int)> select;
  final ReadingSession reader;
  final double extent;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    final phone = displayOf(context).mobile;
    final tick = WpGlyph(
      Icons.check_circle_outline,
      size: 18,
      color: tones.secondary,
    );
    final chapters = reader.edition.chapters;
    final lookup = {
      for (final section in reader.sections) section['href']: section,
    };
    return SliverFixedExtentList.builder(
      itemExtent: extent,
      itemCount: chapters.length,
      itemBuilder: (context, i) {
        final href = chapters[i];
        final section = lookup[href];
        final raw = section?['title'];
        final title = raw is String && raw.trim().isNotEmpty
            ? raw.trim()
            : w.libraryChapter(i + 1);
        final minutes = reader.listening
            ? null
            : reader.look.pace.section(section);
        final current = i == reader.section;
        final complete = reader.completed.contains(href);
        final time = minutes == null ? '' : w.libraryMinutesShort(minutes);
        return Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: Semantics(
            selected: current,
            child: Press(
              [
                title,
                if (current) w.clientCurrentChapter,
                if (complete) w.libraryBookCompleted,
                if (time.isNotEmpty) time,
              ].join(', '),
              () => select((i, 0)),
              Container(
                decoration: current
                    ? pane(
                        radius: onPhone(context, UiCorner.cell, 15),
                        fill: tones.control,
                      )
                    : null,
                padding: const EdgeInsets.symmetric(horizontal: 18),
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    border:
                        i == chapters.length - 1 ||
                            current ||
                            i + 1 == reader.section
                        ? null
                        : Border(
                            bottom: BorderSide(
                              width: .5,
                              color: tones.ink.withValues(alpha: .16),
                            ),
                          ),
                  ),
                  child: Row(
                    spacing: 10,
                    children: [
                      Expanded(
                        child: text(
                          title,
                          17,
                          lines: 1,
                          weight: current ? FontWeight.w600 : FontWeight.w400,
                        ),
                      ),
                      if (complete && !phone) tick,
                      if (time.isNotEmpty)
                        ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: MediaQuery.sizeOf(context).width * .33,
                          ),
                          child: text(
                            time,
                            15,
                            color: tones.secondary,
                            lines: 1,
                          ),
                        ),
                      if (complete && phone) tick,
                    ],
                  ),
                ),
              ),
              radius: onPhone(context, UiCorner.cell, 15),
              grow: false,
            ),
          ),
        );
      },
    );
  }
}

class _Bookmarks extends StatelessWidget {
  const _Bookmarks(this.places, this.reader, this.select);
  final ValueChanged<(int, int)> select;
  final Places places;
  final ReadingSession reader;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    if (places.busy) {
      return const SliverToBoxAdapter(child: LinearProgressIndicator());
    }
    if (places.error != null) {
      return SliverToBoxAdapter(
        child: TextButton(
          onPressed: places.refresh,
          child: Text(w.clientTryLoadingBookmarksAgain),
        ),
      );
    }
    if (places.items.isEmpty) {
      return SliverFillRemaining(
        hasScrollBody: false,
        child: Center(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(32, 24, 32, 48),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                text(
                  w.clientNoBookmarksYet,
                  23,
                  label: true,
                  align: TextAlign.center,
                  phone: PhoneText.lead,
                ),
                gap(6),
                text(
                  w.clientMarkAPlaceWithTheBookmarkAbove,
                  16,
                  color: tones.secondary,
                  align: TextAlign.center,
                  phone: PhoneText.second,
                ),
              ],
            ),
          ),
        ),
      );
    }
    final entries = places.ordered(reader.edition.chapters);
    return SliverList.separated(
      itemCount: entries.length,
      separatorBuilder: (_, _) =>
          const Divider(indent: 22, endIndent: 22, height: 1, thickness: .5),
      itemBuilder: (context, index) {
        final (i, mark) = entries[index];
        return ListTile(
          enabled: i >= 0,
          contentPadding: const EdgeInsets.symmetric(
            horizontal: 22,
            vertical: 8,
          ),
          title: text(
            i < 0
                ? w.clientEarlierEdition
                : chapterLine(w, reader, (i, mark.offset)) ??
                      w.readerOpeningPages,
            14,
            color: tones.secondary,
            phone: PhoneText.second,
          ),
          subtitle: text(
            mark.excerpt,
            18,
            book: true,
            lines: 3,
            phone: PhoneText.body,
          ),
          onTap: i < 0 ? null : () => select((i, mark.offset)),
        );
      },
    );
  }
}
