import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/grid.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/glass_menu.dart';
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import 'book_feed.dart';
import 'covers.dart';
import 'hold_menu.dart';
import 'look.dart';
import 'shelf_page.dart';

class FeedGrid extends StatelessWidget {
  const FeedGrid(
    this.session,
    this.feed,
    this.open, {
    this.first = false,
    super.key,
  });
  final LibrarySession session;
  final BookFeed feed;
  final BookAction open;
  final bool first;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: feed,
    builder: (context, _) {
      if (feed.problem case final problem? when feed.books.isEmpty) {
        return SliverToBoxAdapter(
          child: CouchBand(
            child: Notice(humanError(problem), retry: feed.retry),
          ),
        );
      }
      if (feed.waiting) {
        return const SliverToBoxAdapter(
          child: SizedBox(height: 420, child: CouchWaiting()),
        );
      }
      final size = CouchCovers.cover(context);
      const says = CoverWords.author;
      return CouchGrid(
        memory: ('feed', feed.status),
        count: feed.count,
        columns: CouchCovers.columns,
        height: CoverCell.extent(context, size.height),
        first: first,
        reached: feed.reached,
        name: (i) => switch (feed.at(i)) {
          final book? => bookName(context, book, says),
          null => context.words.commonLoading,
        },
        open: (i) {
          if (feed.at(i) case final book?) open(book);
        },
        hold: (cell, i) {
          if (feed.at(i) case final book?) {
            unawaited(showHoldMenu(cell, session, book, open));
          }
        },
        cell: (context, i) => switch (feed.at(i)) {
          final book? => bookCell(context, session, book, says, size),
          null => _Blank(size),
        },
      );
    },
  );
}

class _Blank extends StatelessWidget {
  const _Blank(this.size);
  final Size size;

  @override
  Widget build(BuildContext context) => Align(
    alignment: AlignmentDirectional.topStart,
    child: Lifted(
      child: Container(
        width: size.width,
        height: size.height,
        decoration: BoxDecoration(
          color: Color.alphaBlend(
            Tones.of(context).ink.withValues(alpha: .08),
            Tones.of(context).canvas,
          ),
          borderRadius: BorderRadius.circular(UiCorner.small),
        ),
      ),
    ),
  );
}

class CouchSort<T> extends StatelessWidget {
  const CouchSort(this.choices, this.now, this.choose, {super.key});
  final Map<T, String> choices;
  final T now;
  final ValueChanged<T> choose;

  @override
  Widget build(BuildContext context) => Builder(
    builder: (button) =>
        CouchButton(context.words.librarySortMenu, Icons.swap_vert, () async {
          final chosen = await showGlassMenu<T>(
            button,
            dismiss: context.words.commonClose,
            width: 420,
            items: [
              for (final MapEntry(:key, :value) in choices.entries)
                GlassMenuItem(key, value, null, checked: key == now),
            ],
          );
          if (chosen != null && button.mounted) choose(chosen);
        }, value: choices[now]),
  );
}

Map<String, String> bookSorts(BuildContext context) {
  final words = context.words;
  return {
    'added': words.libraryNewestFirst,
    'title': words.librarySortTitle,
    'author': words.librarySortAuthor,
  };
}
