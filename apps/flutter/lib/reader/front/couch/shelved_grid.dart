import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../domain/letter_steps.dart';
import '../../../kit.dart';
import '../../../ui/couch/grid.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../book_year.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_time.dart';
import '../../shelves.dart';
import '../library_sections.dart' show seriesStanding;
import '../library_shelf.dart';
import '../parts.dart';
import '../reading_length.dart';
import 'book_feed.dart';
import 'covers.dart';
import 'flat.dart';
import 'hold_hint.dart';
import 'hold_menu.dart';
import 'look.dart';
import 'poster.dart';
import 'shelf_page.dart';
import 'shelved.dart';

CouchGrid shelvedGrid(
  BuildContext context,
  ShelvedLook look, {
  required Object memory,
  required int count,
  required String Function(int index) name,
  required CouchCell cell,
  required ValueChanged<int> open,
  CouchHold? hold,
  Object? Function(int index)? id,
  ValueChanged<int>? reached,
  bool first = false,
  CouchGridHandle? handle,
  LetterSteps? letters,
}) => CouchGrid(
  stays: true,
  letters: letters,
  memory: memory,
  count: count,
  columns: ShelvedLook.columns,
  space: ShelvedLook.space,
  between: look.between(context),
  height: look.extent(context),
  handle: handle,
  first: first,
  reached: reached,
  name: name,
  open: open,
  hold: hold,
  id: id,
  cell: cell,
);

String? posterFacts(BuildContext context, CatalogBook book) {
  final words = context.words;
  final minutes = readingMinutes(context, book);
  final facts = [
    ?firstYear(context, book),
    if (minutes != null && minutes >= 60)
      words.adminUptimeHours((minutes / 60).round(), (minutes / 60).round())
    else if (minutes != null && minutes > 0)
      spelledTime(words, minutes),
  ];
  return facts.isEmpty ? null : facts.join(' · ');
}

Widget shelvedBook(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
) => HoldHint(
  session,
  child: Poster(
    session,
    CoverRef.of(book),
    ShelvedLook.wide,
    says: posterFacts(context, book),
  ),
);

class FeedShelf extends StatelessWidget {
  const FeedShelf(
    this.session,
    this.feed,
    this.open, {
    required this.memory,
    required this.missed,
    this.handle,
    super.key,
  });
  final LibrarySession session;
  final BookFeed feed;
  final BookAction open;
  final Object memory;
  final CouchGridHandle? handle;
  final Widget Function(Object? problem, VoidCallback retry) missed;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: feed,
    builder: (context, _) {
      if (feed.empty && !feed.waiting) return missed(feed.problem, feed.retry);
      if (feed.waiting) {
        return const SliverToBoxAdapter(
          child: SizedBox(height: 420, child: CouchWaiting()),
        );
      }
      final shown = feed.shown;
      return shelvedGrid(
        context,
        ShelvedLook.books,
        id: (i) => shown(i)?.id,
        memory: memory,
        count: feed.count,
        handle: handle,
        letters: feed.letters,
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
          final book? => shelvedBook(context, session, book),
          null => const _Coming(),
        },
      );
    },
  );
}

class _Coming extends StatelessWidget {
  const _Coming();

  @override
  Widget build(BuildContext context) => Lifted(
    radius: 15,
    shine: false,
    child: Container(
      width: ShelvedLook.poster.width,
      height: ShelvedLook.poster.height,
      decoration: BoxDecoration(
        color: Color.alphaBlend(
          Tones.of(
            context,
          ).ink.withValues(alpha: Standing.of(context) ? .25 : .12),
          CouchFlat.color,
        ),
        borderRadius: BorderRadius.circular(15),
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
    this.first = false,
    this.handle,
    this.letters,
    super.key,
  });
  final LibrarySession session;
  final List<CollectionRef> groups;
  final ValueChanged<CollectionRef> open;
  final Object memory;
  final bool first;
  final CouchGridHandle? handle;
  final LetterSteps? letters;

  ShelvedLook get _look => groups.firstOrNull?.type == GroupType.author
      ? ShelvedLook.authors
      : ShelvedLook.groups;

  static String _standing(BuildContext context, CollectionRef one) =>
      one.type == GroupType.series
      ? seriesStanding(context, one)
      : bookCount(context, one.count ?? one.covers.length);

  @override
  Widget build(BuildContext context) => shelvedGrid(
    context,
    _look,
    memory: memory,
    count: groups.length,
    id: (i) => (groups[i].type, groups[i].id),
    first: first,
    handle: handle,
    letters: letters,
    name: (i) => '${groups[i].name}, ${_standing(context, groups[i])}',
    open: (i) => open(groups[i]),
    cell: (context, i) {
      final one = groups[i];
      return Shelved(
        _look,
        title: one.name,
        note: _standing(context, one),
        child: one.type == GroupType.author
            ? AuthorFace(session, one, ShelvedLook.wide)
            : one.covers.isEmpty
            ? NameCover(one.name, ShelvedLook.groups.tall)
            : FannedCovers(session, one.covers),
      );
    },
  );
}

class CollectionShelf extends StatelessWidget {
  const CollectionShelf(
    this.session,
    this.shelves,
    this.open, {
    this.handle,
    super.key,
  });
  final LibrarySession session;
  final List<NamedShelf> shelves;
  final BookAction open;
  final CouchGridHandle? handle;

  @override
  Widget build(BuildContext context) => shelvedGrid(
    context,
    ShelvedLook.groups,
    memory: 'collections',
    count: shelves.length,
    id: (i) => (shelves[i].list, shelves[i].id),
    handle: handle,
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
      return Shelved(
        ShelvedLook.groups,
        title: one.name,
        note: said,
        child: one.books.isEmpty
            ? NameCover(one.name, ShelvedLook.groups.tall)
            : FannedCovers(session, one.books),
      );
    },
  );

  String? _books(BuildContext context, int index) =>
      switch (shelves[index].count) {
        final count? => bookCount(context, count),
        null => null,
      };
}
