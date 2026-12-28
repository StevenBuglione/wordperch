import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../domain/shelf_draft.dart';
import '../../../ui/couch/grid.dart';
import '../../collections/shelf_words.dart';
import '../../components.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../search/library_find.dart';
import '../../shelves.dart';
import '../parts.dart' show bookCount;
import 'covers.dart';
import 'find_entry.dart';
import 'hold_menu.dart';
import 'library_find.dart';
import 'look.dart';
import 'unreached.dart';

abstract final class CouchCovers {
  static const columns = 7;

  static Size cover(BuildContext context) {
    final width = CouchGrid.cellWidth(
      MediaQuery.sizeOf(context).width,
      columns,
    );
    return Size(width, width * 1.5);
  }

  static Widget grid(
    BuildContext context,
    LibrarySession session,
    List<CatalogBook> books,
    BookAction open, {
    required Object memory,
    ValueChanged<int>? reached,
    bool first = false,
  }) {
    final size = cover(context);
    return CouchGrid(
      memory: memory,
      count: books.length,
      id: (i) => books[i].id,
      columns: columns,
      height: size.height,
      first: first,
      reached: reached,
      name: (i) => bookName(context, books[i], CoverWords.author),
      open: (i) => open(books[i]),
      hold: (cell, i) => showHoldMenu(cell, session, books[i], open),
      cell: (context, i) =>
          bookCell(context, session, books[i], CoverWords.author, size),
    );
  }
}

class CouchBooks extends StatelessWidget {
  const CouchBooks(
    this.session,
    this.title,
    this.books,
    this.open, {
    super.key,
  });
  final LibrarySession session;
  final String title;
  final List<CatalogBook> books;
  final BookAction open;

  @override
  Widget build(BuildContext context) => CouchPage(
    session,
    books.firstOrNull,
    Builder(
      builder: (context) => CouchScroll([
        CouchTop.sliver(context, title, note: bookCount(context, books.length)),
        CouchCovers.grid(
          context,
          session,
          books,
          open,
          memory: title,
          first: true,
        ),
      ]),
    ),
  );
}

void openCouchShelf(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  String id,
  String title, {
  bool list = false,
}) => unawaited(
  showPage<void>(
    context,
    CouchShelfPage(session, open, id, title, list: list),
    location: ReaderLocation([if (list) 'list' else 'shelf', id], title),
  ),
);

class CouchShelfPage extends StatefulWidget {
  const CouchShelfPage(
    this.session,
    this.open,
    this.id,
    this.title, {
    this.list = false,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final String id, title;
  final bool list;

  @override
  State<CouchShelfPage> createState() => _CouchShelfPageState();
}

class _CouchShelfPageState extends State<CouchShelfPage> {
  final _books = <CatalogBook>[];
  Json? _shelf;
  Object? _problem;
  String? _cursor;
  int? _total;
  int _wpm = 0, _request = 0;
  bool _busy = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final pace = StyleScope.pace(context).wpm;
    if (_wpm == pace) return;
    _wpm = pace;
    unawaited(_load());
  }

  Future<void> _load({bool more = false}) async {
    if (more && (_busy || _cursor == null)) return;
    final now = ++_request;
    _busy = true;
    try {
      final repo = widget.session.shelves;
      final info = more
          ? _shelf!
          : widget.list
          ? await repo.list(widget.id)
          : await repo.info(widget.id);
      final page = widget.list
          ? null
          : await widget.session.catalog.page(
              shelf: widget.id,
              sort: 'shelf',
              cursor: more ? _cursor : null,
              wpm: _wpm,
            );
      if (!mounted || now != _request) return;
      setState(() {
        if (!more) _books.clear();
        _problem = null;
        _shelf = info;
        _books.addAll(page?.books ?? booksIn(info, 'books'));
        _total = page?.total ?? _total ?? _books.length;
        _cursor = page == null || page.books.isEmpty || page.cursor == _cursor
            ? null
            : page.cursor;
      });
    } on Object catch (error) {
      if (mounted && now == _request) setState(() => _problem = error);
    } finally {
      if (now == _request) _busy = false;
    }
  }

  void _look() => findInLibrary(
    context,
    widget.session,
    widget.open,
    widget.list
        ? FindIn.books([..._books])
        : FindIn.shelf('all', shelf: widget.id),
    before: _books.take(24),
  );

  void _near(int index) {
    if (index > _books.length - CouchCovers.columns * 6) {
      unawaited(_load(more: true));
    }
  }

  @override
  Widget build(BuildContext context) {
    final info = _shelf;
    return CouchPage(
      widget.session,
      _books.firstOrNull,
      Builder(
        builder: (context) => info == null
            ? _problem == null
                  ? const CouchWaiting()
                  : CouchFailure(widget.session.api, _problem!, _load)
            : CouchScroll([
                CouchTop.sliver(
                  context,
                  (info[widget.list ? 'title' : 'name'] as String?) ??
                      widget.title,
                  note: [
                    bookCount(context, _total ?? _books.length),
                    if (info['kind'] == 'smart')
                      shelfRules(
                        context.words,
                        ShelfDraft(true, original: info),
                      ),
                  ].join('  ·  '),
                  more: info['description'] as String?,
                ),
                if (_books.isNotEmpty)
                  SliverToBoxAdapter(
                    child: Padding(
                      padding: const EdgeInsets.only(bottom: 44),
                      child: FindEntry(
                        context.words.findTheseBooks,
                        _look,
                        above: 0,
                      ),
                    ),
                  ),
                if (_books.isEmpty)
                  SliverToBoxAdapter(
                    child: CouchNote(context.words.libraryShelfEmptyTv),
                  )
                else
                  CouchCovers.grid(
                    context,
                    widget.session,
                    _books,
                    widget.open,
                    memory: widget.id,
                    reached: _near,
                    first: true,
                  ),
              ]),
      ),
    );
  }
}
