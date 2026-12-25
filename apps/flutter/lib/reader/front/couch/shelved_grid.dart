import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/grid.dart';
import '../../../ui/couch/lane.dart';
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../../../data/catalog.dart';
import '../authors_list.dart' show WriterRow;
import '../library_sections.dart' show seriesStanding;
import '../library_shelf.dart';
import '../parts.dart';
import 'book_feed.dart';
import 'covers.dart';
import 'hold_hint.dart';
import 'hold_menu.dart';
import 'look.dart';
import 'shelf_page.dart';
import 'shelved.dart';
import 'told.dart';

class ShelvedGrid extends StatelessWidget {
  const ShelvedGrid({
    required this.memory,
    required this.count,
    required this.name,
    required this.cell,
    required this.open,
    this.hold,
    this.reached,
    this.first = false,
    this.roomAbove = CouchBand.roomAbove,
    super.key,
  });
  final Object memory;
  final int count;
  final String Function(int index) name;
  final CouchCell cell;
  final ValueChanged<int> open;
  final CouchHold? hold;
  final ValueChanged<int>? reached;
  final bool first;
  final double roomAbove;

  @override
  Widget build(BuildContext context) => CouchGrid(
    memory: memory,
    count: count,
    columns: ShelvedSize.columns,
    space: ShelvedSize.space,
    between: ShelvedSize.between,
    height: ShelvedSize.extent(context),
    roomAbove: roomAbove,
    first: first,
    reached: reached,
    name: name,
    open: open,
    hold: hold,
    cell: cell,
  );
}

Widget _told(Told? told, ToldItem item, Widget child) =>
    told == null ? child : Tells(told, item, child);

Widget shelvedBook(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  Told? told,
}) => HoldHint(
  child: _told(
    told,
    toldBook(context, book),
    Shelved(
      title: book.title,
      note: book.author,
      child: WholeCover(session, CoverRef.of(book)),
    ),
  ),
);

class FeedShelf extends StatelessWidget {
  const FeedShelf(
    this.session,
    this.feed,
    this.open, {
    this.told,
    this.roomAbove = CouchBand.roomAbove,
    super.key,
  });
  final LibrarySession session;
  final BookFeed feed;
  final BookAction open;
  final Told? told;
  final double roomAbove;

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
      return ShelvedGrid(
        memory: ('feed', feed.status),
        count: feed.count,
        roomAbove: roomAbove,
        reached: feed.reached,
        name: (i) => switch (feed.at(i)) {
          final book? => bookName(context, book, CoverWords.author),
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
          final book? => shelvedBook(context, session, book, told: told),
          null => const _Coming(),
        },
      );
    },
  );
}

class _Coming extends StatelessWidget {
  const _Coming();

  @override
  Widget build(BuildContext context) => Shelved(
    title: '',
    child: EdgedLift(
      radius: 8,
      child: Container(
        width: ShelvedSize.tall * 2 / 3,
        height: ShelvedSize.tall,
        decoration: BoxDecoration(
          color: Tones.of(context).ink.withValues(alpha: .08),
          borderRadius: BorderRadius.circular(8),
        ),
      ),
    ),
  );
}

class GroupShelf extends StatelessWidget {
  const GroupShelf(
    this.session,
    this.groups,
    this.open, {
    required this.memory,
    this.told,
    this.first = false,
    this.roomAbove = CouchBand.roomAbove,
    super.key,
  });
  final LibrarySession session;
  final List<CollectionRef> groups;
  final ValueChanged<CollectionRef> open;
  final Object memory;
  final Told? told;
  final bool first;
  final double roomAbove;

  static String _standing(BuildContext context, CollectionRef one) =>
      one.type == GroupType.series
      ? seriesStanding(context, one)
      : WriterRow.standing(context, one);

  @override
  Widget build(BuildContext context) => ShelvedGrid(
    memory: memory,
    count: groups.length,
    first: first,
    roomAbove: roomAbove,
    name: (i) => '${groups[i].name}, ${_standing(context, groups[i])}',
    open: (i) => open(groups[i]),
    cell: (context, i) {
      final one = groups[i];
      return _told(
        told,
        toldGroup(context, one),
        Shelved(
          title: one.name,
          note: _standing(context, one),
          child: one.type == GroupType.author
              ? AuthorFace(session, one)
              : one.covers.isEmpty
              ? NameCover(one.name)
              : FannedCovers(session, one.covers),
        ),
      );
    },
  );
}

class CollectionShelf extends StatelessWidget {
  const CollectionShelf(
    this.session,
    this.shelves,
    this.open, {
    this.told,
    this.roomAbove = CouchBand.roomAbove,
    super.key,
  });
  final LibrarySession session;
  final List<NamedShelf> shelves;
  final BookAction open;
  final Told? told;
  final double roomAbove;

  @override
  Widget build(BuildContext context) => ShelvedGrid(
    memory: 'collections',
    count: shelves.length,
    roomAbove: roomAbove,
    name: (i) => [shelves[i].name, ?_books(context, i)].join(', '),
    open: (i) => openCouchShelf(
      context,
      session,
      open,
      shelves[i].id,
      shelves[i].name,
      list: shelves[i].list,
    ),
    cell: (context, i) {
      final one = shelves[i];
      final said = _books(context, i);
      return _told(
        told,
        (id: one.id, title: one.name, facts: [?said]),
        Shelved(
          title: one.name,
          note: said,
          child: one.books.isEmpty
              ? NameCover(one.name)
              : FannedCovers(session, one.books),
        ),
      );
    },
  );

  String? _books(BuildContext context, int index) =>
      switch (shelves[index].count) {
        final count? => bookCount(context, count),
        null => null,
      };
}
