import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart' show ReadingWay;
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'contents/sheet.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'page_icons.dart';
import 'panel_row.dart';
import 'place_store.dart';
import 'plugins/views.dart';
import 'reading_index.dart';
import 'reading_session.dart';

export 'place_store.dart';

class BookmarkButton extends StatelessWidget {
  const BookmarkButton(this.places, this.r, {this.quiet = false, super.key});
  final bool quiet;
  final Places places;
  final ReadingSession r;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: places,
    builder: (c, _) {
      final saved = places.here(r) != null;
      if (places.busy) {
        return const SizedBox.square(
          dimension: 44,
          child: Center(
            child: SizedBox.square(
              dimension: 18,
              child: CircularProgressIndicator(strokeWidth: 2),
            ),
          ),
        );
      }
      Future<void> toggle() async {
        await places.toggle(r);
        if (c.mounted && places.error != null) {
          toast(c, humanError(places.error!));
        }
      }

      if (quiet && !saved) {
        return pageButton(
          context.words.clientAddBookmark,
          PageIcon.bookmark,
          toggle,
          tint: pageInk(context, r),
        );
      }
      return circle(
        saved
            ? context.words.readerRemoveBookmark
            : context.words.clientAddBookmark,
        saved ? Icons.bookmark_rounded : Icons.bookmark_border_rounded,
        toggle,
        flat: true,
        tint: pageInk(context, r),
      );
    },
  );
}

typedef _Target = (int, int);
Future<void> chapters(
  BuildContext context,
  ReadingSession r,
  Places places,
  FutureOr<void> Function(int, int) load, {
  required bool offline,
  bool bookmarks = false,
  ContentsActs acts = (about: null, write: null, review: null),
}) async {
  r.pause();
  unawaited(places.refresh());
  if (displayOf(context).mobile) {
    final place = await showContents(
      context,
      r,
      places,
      offline: offline,
      tab: bookmarks ? ContentsTab.bookmarks : ContentsTab.contents,
      acts: acts,
    );
    if (place == null || !context.mounted) return;
    final (section, offset, way) = place;
    await load(section, offset);
    if (!context.mounted) return;
    if (way == ReadingWay.listen && !r.listening) r.listen();
    if (way == ReadingWay.page) r.mode(false);
    return;
  }
  final destination = displayOf(context).readerChrome
      ? await showReadingIndex(
          context,
          r,
          places,
          offline: offline,
          saved: bookmarks,
        )
      : await showPanel<_Target>(
          context,
          _Contents(r, places, offline, bookmarks),
        );
  if (destination != null && context.mounted) {
    await load(destination.$1, destination.$2);
  }
}

class _Contents extends StatefulWidget {
  const _Contents(this.r, this.places, this.offline, this.bookmarks);
  final bool bookmarks;
  final bool offline;
  final ReadingSession r;
  final Places places;
  @override
  State<_Contents> createState() => _ContentsState();
}

class _ContentsState extends State<_Contents> {
  late bool saved = widget.bookmarks;
  @override
  Widget build(BuildContext context) {
    final r = widget.r, places = widget.places;
    final chapters = r.edition.chapters;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (displayOf(context).couch && saved)
          ListenableBuilder(
            listenable: places,
            builder: (c, _) => ListTile(
              autofocus: true,
              title: Text(
                places.here(r) == null
                    ? c.words.tvReaderAddBookmark
                    : c.words.tvReaderRemoveBookmark,
              ),
              onTap: places.busy ? null : () => places.toggle(r),
            ),
          ),
        SegmentedButton<bool>(
          style: displayOf(context).couch
              ? SegmentedButton.styleFrom(
                  textStyle: type(25),
                  minimumSize: const Size(202, 62),
                )
              : null,
          segments: [
            ButtonSegment(
              value: false,
              label: Text(context.words.libraryBookChapters),
            ),
            ButtonSegment(
              value: true,
              label: Text(context.words.readerBookmarks),
            ),
          ],
          selected: {saved},
          showSelectedIcon: false,
          onSelectionChanged: (v) => setState(() => saved = v.single),
        ),
        gap(12),
        if (!widget.offline && !displayOf(context).couch)
          PluginSurface(
            PluginViews(
              places.store.api,
              PluginSlot.reader,
              book: places.store.book,
              href: r.href,
            ),
          ),
        if (!saved)
          for (var i = 0; i < chapters.length; i++)
            PanelRow(
              ListTile(
                title: Text('Chapter ${i + 1}'),
                subtitle: switch (r.look.pace.section(
                  r.sections.where((s) => s['href'] == chapters[i]).firstOrNull,
                )) {
                  final int n => Text('$n min'),
                  null => null,
                },
                selected: i == r.section,
                autofocus: displayOf(context).couch && i == r.section,
                trailing: r.completed.contains(chapters[i])
                    ? WpGlyph(
                        Icons.check_circle_outline,
                        semanticLabel: context.words.libraryBookCompleted,
                      )
                    : i == r.section
                    ? WpGlyph(
                        Icons.check,
                        semanticLabel: context.words.clientCurrentChapter,
                      )
                    : null,
                onTap: () => Navigator.pop(context, (i, 0)),
              ),
            )
        else
          ListenableBuilder(
            listenable: places,
            builder: (c, _) {
              if (places.busy) return const LinearProgressIndicator();
              if (places.error != null) {
                return TextButton(
                  onPressed: places.refresh,
                  child: Text(context.words.clientTryLoadingBookmarksAgain),
                );
              }
              if (places.items.isEmpty) {
                return Notice(
                  context.words.clientMarkAPlaceWithTheBookmarkAbove,
                );
              }
              final items = places.ordered(chapters);
              return Column(
                children: items.map((entry) {
                  final (i, mark) = entry;
                  return PanelRow(
                    ListTile(
                      leading: const WpGlyph(Icons.bookmark),
                      enabled: i >= 0,
                      title: Text(
                        i < 0
                            ? context.words.clientEarlierEdition
                            : chapterLine(context.words, r, (i, mark.offset)) ??
                                  context.words.readerOpeningPages,
                      ),
                      subtitle: Text(
                        mark.excerpt,
                        maxLines: 3,
                        overflow: TextOverflow.ellipsis,
                      ),
                      onTap: i < 0
                          ? null
                          : () => Navigator.pop(c, (i, mark.offset)),
                    ),
                  );
                }).toList(),
              );
            },
          ),
      ],
    );
  }
}
