import 'dart:async';

import 'package:flutter/material.dart';

import '../data/bookmarks.dart';
import '../domain/print_layout.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'page_icons.dart';
import 'panel_row.dart';
import 'plugins/views.dart';
import 'reading_session.dart';

class Places extends ChangeNotifier {
  Places(this.store) {
    unawaited(refresh());
  }
  final Bookmarks store;
  List<Bookmark> items = [];
  Object? error;
  bool busy = false, _closed = false;
  Bookmark? here(ReadingSession r) =>
      items.where((b) => b.href == r.href && b.offset == r.offset).firstOrNull;
  Future<void> refresh() => _run(() async {
    items = await store.list();
  });
  Future<void> togglePage(List<Bookmark> existing, PageMark location) =>
      _run(() async {
        if (existing.isNotEmpty) {
          for (final item in existing) {
            await store.remove(item);
            items.remove(item);
          }
        } else {
          final saved = await store.addExcerpt(
            location.href,
            location.offset,
            location.excerpt,
          );
          items = [...items, saved];
        }
      });
  Future<void> toggle(ReadingSession r) async {
    if (busy) return;
    final mark = here(r);
    final href = r.href, at = r.offset, text = r.text;
    await _run(() async {
      if (mark == null) {
        final saved = await store.add(href, at, text);
        items = [...items, saved];
      } else {
        await store.remove(mark);
        items.remove(mark);
      }
    });
  }

  Future<void> _run(Future<void> Function() fn) async {
    if (busy || _closed) return;
    error = null;
    busy = true;
    notifyListeners();
    try {
      await fn();
    } on Object catch (e) {
      error = e;
    } finally {
      busy = false;
      if (!_closed) notifyListeners();
    }
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}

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
          tint: pageInk(r),
        );
      }
      return circle(
        saved
            ? context.words.readerRemoveBookmark
            : context.words.clientAddBookmark,
        saved ? Icons.bookmark_rounded : Icons.bookmark_border_rounded,
        toggle,
        flat: true,
        tint: pageInk(r),
      );
    },
  );
}

typedef _Target = (int, int);
Future<void> chapters(
  BuildContext context,
  ReadingSession r,
  Places places,
  void Function(int, int) load, {
  required bool offline,
  bool bookmarks = false,
}) async {
  r.pause();
  unawaited(places.refresh());
  final destination = await showPanel<_Target>(
    context,
    _Contents(r, places, offline, bookmarks),
  );
  if (destination != null && context.mounted) {
    load(destination.$1, destination.$2);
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
              final items = [...places.items]
                ..sort((a, b) {
                  final order = chapters
                      .indexOf(a.href)
                      .compareTo(chapters.indexOf(b.href));
                  return order == 0 ? a.offset.compareTo(b.offset) : order;
                });
              return Column(
                children: items.map((mark) {
                  final i = chapters.indexOf(mark.href);
                  return PanelRow(
                    ListTile(
                      leading: const WpGlyph(Icons.bookmark),
                      enabled: i >= 0,
                      title: Text(
                        i < 0
                            ? context.words.clientEarlierEdition
                            : 'Chapter ${i + 1}',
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
