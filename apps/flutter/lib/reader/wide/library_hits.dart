import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../kit.dart';
import '../collection_page.dart';
import '../collections/shelf_index.dart';
import '../components.dart';
import '../cover_grid.dart';
import '../front/authors_list.dart';
import '../front/library_shelf.dart' show NamedShelf;
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../search/library_find.dart';
import '../shelves.dart';
import 'arrows.dart';
import 'beside.dart';
import 'groups.dart';
import 'parts.dart';
import 'room.dart';

abstract final class LibraryHits {
  static const _most = 4;

  static VoidCallback? first(
    BuildContext context,
    LibrarySession session,
    BookAction open,
    LibraryFound found,
  ) {
    final sought = found.term.toLowerCase();
    final named = found.books
        .where((book) => book.title.toLowerCase().startsWith(sought))
        .firstOrNull;
    if (named != null) return () => open(named);
    final group = found.authors.firstOrNull ?? found.series.firstOrNull;
    if (group != null) return () => _group(context, session, open, group);
    final shelf = found.collections.firstOrNull;
    if (shelf != null) return () => _shelf(context, session, open, shelf);
    final book = found.books.firstOrNull;
    return book == null ? null : () => open(book);
  }

  static void _group(
    BuildContext context,
    LibrarySession session,
    BookAction open,
    CollectionRef one,
  ) => unawaited(showGroup(context, session, open, one.type, one.id));

  static void _shelf(
    BuildContext context,
    LibrarySession session,
    BookAction open,
    NamedShelf one,
  ) => openShelf(context, session, open, one.id, one.name, list: one.list);

  static List<Widget> slivers(
    BuildContext context,
    LibrarySession session,
    BookAction open,
    LibraryFind find, {
    required VoidCallback widen,
  }) {
    final words = context.words;
    final side = WideRoom.sideOf(context);
    final below = SliverToBoxAdapter(
      child: SizedBox(height: PhoneChrome.clearanceOf(context) + 24),
    );
    final found = find.found;
    if (found == null) {
      return [
        SliverToBoxAdapter(
          child: switch (find.problem) {
            final error? => Notice(humanError(error), retry: find.refresh),
            null => const Padding(
              padding: EdgeInsets.only(top: 80),
              child: Center(child: CircularProgressIndicator.adaptive()),
            ),
          },
        ),
        below,
      ];
    }
    if (found.empty) {
      return [
        SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.only(top: 80),
            child: Column(
              children: [
                Semantics(
                  liveRegion: true,
                  child: text(
                    words.wideNothingMatches(found.term),
                    PhoneText.lead.size,
                    align: TextAlign.center,
                    color: Tones.of(context).coverCaption,
                  ),
                ),
                if (!find.within.whole) ...[
                  gap(18),
                  action(words.wideFindBooks, Icons.search, widen),
                ],
              ],
            ),
          ),
        ),
        below,
      ];
    }
    final rows = [
      if (found.authors.isNotEmpty)
        _part(words.libraryAuthors, [
          for (final one in found.authors.take(_most))
            ListLine(
              one.name,
              detail: WriterRow.standing(context, one),
              leading: RowPicture(session, one),
              run: () => _group(context, session, open, one),
            ),
        ]),
      if (found.series.isNotEmpty)
        _part(words.librarySeries, [
          for (final one in found.series.take(_most))
            ListLine(
              one.name,
              detail: [
                ?one.author,
                bookCount(context, one.count ?? one.covers.length),
              ].join(', '),
              leading: RowPicture(session, one),
              run: () => _group(context, session, open, one),
            ),
        ]),
      if (found.collections.isNotEmpty)
        _part(words.libraryCollections, [
          for (final one in found.collections.take(_most))
            ListLine(
              one.name,
              detail: switch (one.count) {
                final count? => bookCount(context, count),
                null => null,
              },
              leading: SizedBox(
                width: 34,
                height: 48,
                child: switch (one.books.firstOrNull) {
                  final book? => Center(
                    child: SeatedCover(session, book, 48, widest: 34),
                  ),
                  null => null,
                },
              ),
              run: () => _shelf(context, session, open, one),
            ),
        ]),
    ];
    return [
      if (rows.isNotEmpty)
        SliverToBoxAdapter(
          child: Padding(
            padding: EdgeInsets.fromLTRB(
              side - UiEdge.page,
              0,
              side - UiEdge.page,
              26,
            ),
            child: ArrowReach(_abreast(context, rows)),
          ),
        ),
      if (found.books.isNotEmpty) ...[
        SliverToBoxAdapter(
          child: WideRow(
            Padding(
              padding: const EdgeInsets.fromLTRB(
                UiEdge.page,
                0,
                UiEdge.page,
                12,
              ),
              child: Semantics(
                header: true,
                liveRegion: true,
                child: text(
                  bookCount(context, found.count ?? found.books.length),
                  PhoneText.second.size,
                  weight: FontWeight.w600,
                  color: quiet(context),
                  tracking: -.2,
                ),
              ),
            ),
          ),
        ),
        ArrowReach(CoverGrid(session, found.books, open, framed: true)),
      ],
      below,
    ];
  }

  static Widget _part(String name, List<Widget> lines) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [ListTop(name), ...lines],
  );

  static Widget _abreast(BuildContext context, List<Widget> parts) {
    final across = MediaQuery.sizeOf(context).width >= WideRoom.columns ? 3 : 2;
    return Wrap(
      runSpacing: 8,
      children: [
        for (final part in parts)
          FractionallySizedBox(widthFactor: 1 / across, child: part),
      ],
    );
  }
}
