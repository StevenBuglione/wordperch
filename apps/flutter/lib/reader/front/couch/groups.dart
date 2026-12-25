import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/grid.dart';
import '../../collection_page.dart' show showGroup;
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../groups_page.dart' show GroupSort, fileGroups;
import '../library_shelf.dart';
import '../parts.dart';
import 'feed_grid.dart';
import 'group_cells.dart';
import 'look.dart';
import 'shelf_page.dart';

List<Pile> shelfPiles(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  List<NamedShelf> shelves,
) => [
  for (final one in shelves)
    (
      name: one.name,
      standing: one.count == null ? null : bookCount(context, one.count!),
      books: one.books,
      line: null,
      open: () => openCouchShelf(
        context,
        session,
        open,
        one.id,
        one.name,
        list: one.list,
      ),
    ),
];

class PileGrid extends StatelessWidget {
  const PileGrid(
    this.session,
    this.piles, {
    required this.memory,
    this.first = false,
    super.key,
  });
  final LibrarySession session;
  final List<Pile> piles;
  final Object memory;
  final bool first;

  static const _columns = 6;

  @override
  Widget build(BuildContext context) => CouchGrid(
    memory: memory,
    count: piles.length,
    columns: _columns,
    space: 58,
    height: PileSize.extent(context),
    first: first,
    name: (i) => pileName(piles[i]),
    open: (i) => piles[i].open(),
    cell: (context, i) =>
        PileCell(session, piles[i].name, piles[i].standing, piles[i].books),
  );
}

class AuthorGrid extends StatelessWidget {
  const AuthorGrid(
    this.session,
    this.authors,
    this.open, {
    required this.memory,
    this.first = false,
    super.key,
  });
  final LibrarySession session;
  final List<CollectionRef> authors;
  final ValueChanged<CollectionRef> open;
  final Object memory;
  final bool first;

  @override
  Widget build(BuildContext context) => CouchGrid(
    memory: memory,
    count: authors.length,
    columns: 5,
    height: AuthorSize.extent(context),
    first: first,
    name: (i) => AuthorCell.said(context, authors[i]),
    open: (i) => open(authors[i]),
    cell: (context, i) => AuthorCell(session, authors[i]),
  );
}

class CouchGroups extends StatefulWidget {
  const CouchGroups(this.session, this.open, this.type, {super.key});
  final LibrarySession session;
  final BookAction open;
  final GroupType type;

  @override
  State<CouchGroups> createState() => _CouchGroupsState();
}

class _CouchGroupsState extends State<CouchGroups> {
  List<CollectionRef>? _groups;
  List<CollectionRef> _rows = const [];
  GroupSort _sort = GroupSort.filed;
  Object? _problem;
  int _request = 0;

  bool get _authors => widget.type == GroupType.author;

  @override
  void initState() {
    super.initState();
    widget.session.addListener(_load);
    unawaited(_load());
  }

  @override
  void dispose() {
    widget.session.removeListener(_load);
    super.dispose();
  }

  Future<void> _load() async {
    final now = ++_request;
    try {
      final found = await widget.session.browse.index(widget.type, covers: 3);
      if (!mounted || now != _request) return;
      setState(() {
        _groups = found;
        _problem = null;
        _file();
      });
    } on Object catch (error) {
      if (mounted && now == _request) setState(() => _problem = error);
    }
  }

  void _file() =>
      _rows = [for (final row in fileGroups(_groups!, _sort)) row.item];

  void _open(CollectionRef one) => unawaited(
    showGroup(context, widget.session, widget.open, one.type, one.id),
  );

  List<CollectionRef> _begun(List<CollectionRef> all) => [
    ...all.where((one) => one.status == 'reading'),
    if (!_authors)
      ...all.where(
        (one) =>
            one.status != 'reading' &&
            one.read > 0 &&
            one.read < (one.count ?? one.read),
      ),
  ].take(12).toList();

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final title = _authors ? words.libraryAuthors : words.librarySeries;
    final all = _groups;
    final begun = all == null ? const <CollectionRef>[] : _begun(all);
    final split = begun.isNotEmpty && begun.length < (all?.length ?? 0);
    return CouchPage(
      widget.session,
      null,
      Builder(
        builder: (context) => CouchScroll([
          CouchTop.sliver(
            context,
            title,
            note: all == null || all.isEmpty
                ? null
                : words.libraryOnYourShelf(grouped(context, all.length)),
            trailing: (all?.length ?? 0) < 2 ? null : _sorts(context),
          ),
          if (all == null)
            SliverToBoxAdapter(
              child: _problem == null
                  ? const SizedBox(height: 420, child: CouchWaiting())
                  : Notice(humanError(_problem!), retry: _load),
            )
          else if (all.isEmpty)
            SliverToBoxAdapter(
              child: CouchNote(
                _authors
                    ? words.libraryAuthorsNoneNote
                    : words.librarySeriesNoneNote,
              ),
            )
          else ...[
            if (split)
              SliverToBoxAdapter(
                child: Padding(
                  padding: const EdgeInsets.only(bottom: CouchSize.between),
                  child: _authors
                      ? AuthorLane(
                          widget.session,
                          words.libraryYouAreReading,
                          begun,
                          _open,
                          first: true,
                        )
                      : PileLane(widget.session, words.libraryInProgress, [
                          for (final one in begun)
                            groupPile(context, one, _open),
                        ], first: true),
                ),
              ),
            if (_authors)
              AuthorGrid(
                widget.session,
                _rows,
                _open,
                memory: ('authors', _sort),
                first: !split,
              )
            else
              PileGrid(
                widget.session,
                [for (final one in _rows) groupPile(context, one, _open)],
                memory: ('groups', _sort),
                first: !split,
              ),
          ],
        ]),
      ),
    );
  }

  Widget _sorts(BuildContext context) {
    final words = context.words;
    return CouchSort<GroupSort>(
      {
        GroupSort.filed: _authors
            ? words.librarySortLastName
            : words.librarySortName,
        GroupSort.second: _authors
            ? words.librarySortFirstName
            : words.librarySortAuthor,
        GroupSort.most: words.librarySortMostBooks,
      },
      _sort,
      (choice) => setState(() {
        _sort = choice;
        _file();
      }),
    );
  }
}

class CouchCollections extends StatefulWidget {
  const CouchCollections(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;

  @override
  State<CouchCollections> createState() => _CouchCollectionsState();
}

class _CouchCollectionsState extends State<CouchCollections> {
  late Future<List<NamedShelf>> _all = LibraryShelf.named(widget.session);

  @override
  Widget build(BuildContext context) => CouchPage(
    widget.session,
    null,
    FutureBuilder(
      future: _all,
      builder: (context, found) => CouchScroll([
        CouchTop.sliver(context, context.words.libraryCollections),
        if (found.data case final all?)
          PileGrid(
            widget.session,
            shelfPiles(context, widget.session, widget.open, all),
            memory: 'collections',
            first: true,
          )
        else
          SliverToBoxAdapter(
            child: found.hasError
                ? CouchBand(
                    child: Notice(
                      humanError(found.error!),
                      retry: () => setState(() {
                        _all = LibraryShelf.named(widget.session);
                      }),
                    ),
                  )
                : const SizedBox(height: 420, child: CouchWaiting()),
          ),
      ]),
    ),
  );
}
