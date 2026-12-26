import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/arrival.dart';
import '../data/browse.dart';
import '../data/catalog.dart';
import '../data/offline/kept_item.dart';
import '../domain/loaded_pages.dart';
import '../kit.dart';
import '../presets.dart';
import '../ui/wp_glyph.dart';
import 'collection_chrome.dart';
import 'collections/shelf_index.dart';
import 'components.dart';
import 'cover_grid.dart';
import 'cover_stage.dart';
import 'directory_row.dart';
import 'download_controls.dart';
import 'i18n/language.dart';
import 'library_controls.dart';
import 'library_notice.dart';
import 'library_session.dart';
import 'library_shelf_page.dart';
import 'listening/play_book.dart';
import 'looks_again.dart';
import 'page_top.dart';
import 'phone_chrome.dart';
import 'rereads.dart';
import 'search_groups.dart';
import 'settings/heading.dart';
import 'shelves.dart';

class LibraryGrid extends StatefulWidget {
  const LibraryGrid(this.session, this.open, {super.key, this.read})
    : only = null,
      seed = null,
      frame = null;
  const LibraryGrid.only(
    this.session,
    this.open,
    String this.only, {
    super.key,
    this.read,
  }) : seed = null,
       frame = null;
  const LibraryGrid.framed(
    this.session,
    this.open, {
    required Widget Function(LibraryGridState grid) this.frame,
    this.seed,
    this.read,
    super.key,
  }) : only = null;
  final LibrarySession session;
  final BookAction open;
  final BookAction? read;
  final String? only;
  final ShelfPage? seed;
  final Widget Function(LibraryGridState grid)? frame;
  @override
  State<LibraryGrid> createState() => LibraryGridState();
}

class LibraryGridState extends State<LibraryGrid> with Rereads<LibraryGrid> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => refresh();

  int facetsVersion = 0;
  int? shelfCount, listCount, savedCount;
  Map<String, int> counts = {};
  Json? syncing;
  Arrival? arriving;
  int? total, listed;
  bool dropped = false;

  Future<void> facets() async {
    final run = ++facetsVersion;
    Future<void> read(
      Future<int> Function() query,
      ValueChanged<int> commit,
    ) async {
      try {
        final count = await query();
        if (mounted && run == facetsVersion) setState(() => commit(count));
      } on Exception catch (_) {}
    }

    final local = widget.session.downloads;
    final repo = widget.session.shelves;
    await Future.wait([
      read(() async => (await repo.lists()).length, (n) => listCount = n),
      read(() async {
        final data = await repo.shelves();
        return (data['mine'] as List? ?? []).length +
            (data['shared'] as List? ?? []).length;
      }, (n) => shelfCount = n),
      if (local != null && !widget.session.api.isDisplay)
        read(
          () async => (await local.items()).where((v) => !v.automatic).length,
          (n) => savedCount = n,
        ),
    ]);
  }

  final scroll = ScrollController();
  late String status = widget.only ?? 'all';
  String sort = 'added', query = '';
  LoadedPages<CatalogBook> pages = LoadedPages((book) => book.id);
  ({LoadedPages<CatalogBook> pages, String? cursor, int? listed, double at})?
  _left;
  List<CatalogBook> get books => pages.items;
  Json? index;
  bool get whole => status == 'all' && query.isEmpty;
  bool get grouping => status == 'lists' || status == 'shelves';
  List<KeptItem> saved = [];
  String? cursor;
  int generation = 0;
  bool loading = false;
  Object? problem;
  @override
  void initState() {
    super.initState();
    scroll.addListener(more);
    unawaited(facets());
    if (widget.seed case final seed?) {
      pages.add(null, seed.books);
      cursor = seed.cursor;
      total = listed = seed.total;
      counts = seed.counts;
      syncing = seed.syncing;
      arriving = seed.arriving;
      return;
    }
    unawaited(load());
  }

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  void more() {
    unawaited(renew());
    if (!loading &&
        problem == null &&
        cursor != null &&
        scroll.position.extentAfter < 600) {
      unawaited(load());
    }
  }

  void refresh() {
    unawaited(facets());
    if (books.isEmpty) {
      reset();
      return;
    }
    if (grouping || status == 'saved') {
      generation++;
      unawaited(load(replace: true));
      return;
    }
    if (loading) generation++;
    loading = false;
    pages.age();
    unawaited(renew(first: true));
  }

  bool renewing = false;

  int? get agedOnScreen {
    if (!scroll.hasClients || !scroll.position.hasContentDimensions) {
      return null;
    }
    final at = scroll.position;
    final extent = at.maxScrollExtent + at.viewportDimension;
    return pages.agedBetween(
      at.pixels / extent,
      (at.pixels + at.viewportDimension) / extent,
    );
  }

  Future<void> renew({bool first = false}) async {
    if (renewing && !first) return;
    final version = first ? ++generation : generation;
    var next = first ? 0 : agedOnScreen;
    if (next == null) return;
    renewing = true;
    try {
      while (next != null) {
        final page = await widget.session.catalog.page(
          cursor: pages.cursorOf(next),
          query: query,
          status: status,
          sort: sort,
        );
        if (!mounted || generation != version) return;
        final moved = next == 0 && whole && page.total != total;
        if (moved || !pages.renew(next, page.books)) {
          return startOver();
        }
        setState(() {
          if (next == 0) {
            if (query.isEmpty && page.counts.isNotEmpty) counts = page.counts;
            syncing = page.syncing;
            arriving = page.arriving;
          }
        });
        next = agedOnScreen;
      }
    } on Object {
      if (mounted && generation == version) startOver();
    } finally {
      if (generation == version) renewing = false;
    }
  }

  Future<void> lookAgain() async {
    if (loading || renewing || grouping || status == 'saved') return;
    final version = generation;
    final ShelfPage page;
    try {
      page = await widget.session.catalog.page(
        query: query,
        status: status,
        sort: sort,
      );
    } on Object catch (_) {
      return;
    }
    if (!mounted || version != generation) return;
    if (books.isNotEmpty) {
      if (page.total != listed && !shrinks(page)) return startOver();
    } else {
      pages.add(null, page.books);
      cursor = page.cursor;
      problem = null;
      listed = page.total;
      if (whole) total = page.total;
      if (query.isEmpty && page.counts.isNotEmpty) counts = page.counts;
    }
    setState(() {
      syncing = page.syncing;
      arriving = page.arriving;
    });
  }

  bool shrinks(ShelfPage page) =>
      books.isNotEmpty &&
      page.arriving != null &&
      (page.total ?? page.books.length) < (listed ?? books.length);

  void startOver() {
    generation++;
    renewing = false;
    unawaited(load(replace: true));
  }

  void reset() {
    generation++;
    cursor = null;
    _left = null;
    renewing = false;
    pages.clear();
    saved = [];
    index = null;
    problem = null;
    if (scroll.hasClients) scroll.jumpTo(0);
    unawaited(load());
  }

  void turn({String? status, String? sort, String? query}) {
    final same =
        (status ?? this.status) == this.status &&
        (sort ?? this.sort) == this.sort &&
        (query ?? this.query) == this.query;
    if (same) return;
    final only =
        (status ?? this.status) == this.status &&
        (sort ?? this.sort) == this.sort;
    final left = _left;
    if (!only) _left = null;
    if (only && this.query.isEmpty && books.isNotEmpty) {
      _left = (
        pages: pages.copy(),
        cursor: cursor,
        listed: listed,
        at: scroll.hasClients ? scroll.offset : 0,
      );
    } else if (only && query == '' && left != null) {
      return _return(left);
    }
    this.status = status ?? this.status;
    this.sort = sort ?? this.sort;
    this.query = query ?? this.query;
    generation++;
    renewing = false;
    unawaited(load(replace: true, first: true));
  }

  void _return(
    ({LoadedPages<CatalogBook> pages, String? cursor, int? listed, double at})
    left,
  ) {
    generation++;
    setState(() {
      _left = null;
      query = '';
      renewing = loading = false;
      problem = null;
      pages = left.pages..age();
      cursor = left.cursor;
      listed = left.listed;
    });
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !scroll.hasClients || query.isNotEmpty) return;
      scroll.jumpTo(left.at.clamp(0, scroll.position.maxScrollExtent));
      unawaited(renew(first: true));
    });
  }

  Future<void> load({bool replace = false, bool first = false}) async {
    final version = generation;
    setState(() {
      loading = true;
      problem = null;
    });
    try {
      if (grouping) {
        final repo = widget.session.shelves;
        final value = status == 'lists'
            ? <String, dynamic>{'mine': await repo.lists()}
            : await repo.shelves();
        if (mounted && version == generation) index = value;
        return;
      }
      if (status == 'saved') {
        final downloads = widget.session.downloads!;
        final entries = await downloads.items();
        dropped = await downloads.books.takeDropped() || dropped;
        if (!mounted || generation != version) return;
        saved = entries.where((e) => !e.automatic).toList();
        String label(KeptItem e) =>
            (sort == 'title' ? e.book.title : e.book.author ?? '')
                .toLowerCase();
        saved.sort(
          (a, b) => sort == 'added'
              ? b.date.compareTo(a.date)
              : label(a).compareTo(label(b)),
        );
        return;
      }
      var next = replace ? null : cursor;
      final replacement = <(String?, List<CatalogBook>)>[];
      var read = 0;
      do {
        final page = await widget.session.catalog.page(
          cursor: next,
          query: query,
          status: status,
          sort: sort,
        );
        if (!mounted || generation != version) return;
        if (next == null) {
          if (replace && !first && shrinks(page)) {
            syncing = page.syncing;
            arriving = page.arriving;
            return;
          }
          listed = page.total;
          if (whole) total = page.total;
          if (query.isEmpty && page.counts.isNotEmpty) counts = page.counts;
          syncing = page.syncing;
          arriving = page.arriving;
        }
        replacement.add((next, page.books));
        read += page.books.length;
        if (page.cursor == next || page.books.isEmpty) {
          next = null;
          break;
        }
        next = page.cursor;
      } while (replace && !first && next != null && read < books.length);
      if (replace) pages.clear();
      if (first && scroll.hasClients) scroll.jumpTo(0);
      for (final (cursor, books) in replacement) {
        pages.add(cursor, books);
      }
      cursor = next;
    } on Object catch (e) {
      if (version == generation) {
        if (e is ApiFailure && e.libraryAway && books.isEmpty && !grouping) {
          arriving = Arrival.slow;
        } else {
          problem = e;
        }
      }
    } finally {
      if (mounted && version == generation) setState(() => loading = false);
    }
  }

  void group(GroupType t) => showPage<void>(
    context,
    CollectionDock.browse(context, GroupIndex(widget.session, widget.open, t)),
    location: ReaderLocation([
      t == GroupType.author ? 'authors' : 'series',
    ], t == GroupType.author ? 'Authors' : 'Series'),
  );

  void browse(String shelf) => unawaited(
    showLibraryShelf(
      context,
      widget.session,
      widget.open,
      shelf,
      read: widget.read,
    ),
  );

  void choose(String id) {
    if (status == id) return;
    status = id;
    reset();
  }

  void arrange(String value) {
    if (value == sort) return;
    sort = value;
    reset();
  }

  Map<String, int?> tally(Display d) => {
    'all': counts['all'] ?? total,
    for (final id in ['reading', 'unread', 'finished']) id: counts[id],
    if (counts['listening'] != null || status == 'listening')
      'listening': counts['listening'],
    if (!d.couch &&
        widget.read != null &&
        ((savedCount ?? 0) > 0 || status == 'saved'))
      'saved': savedCount,
    if ((listCount ?? 0) > 0 || status == 'lists') 'lists': listCount,
    if (!d.couch || (shelfCount ?? 0) > 0 || status == 'shelves')
      'shelves': shelfCount == 0 ? null : shelfCount,
  };

  Widget results(Display d) => grouping && index != null
      ? ShelfIndex(
          widget.session,
          widget.open,
          index!,
          lists: status == 'lists',
        )
      : status == 'saved'
      ? SliverPadding(
          padding: EdgeInsets.symmetric(
            horizontal: d.mobile ? d.discoveryEdge - 16 : d.inset,
          ),
          sliver: SliverList.builder(
            itemCount: saved.length,
            itemBuilder: (c, i) {
              final entry = saved[i];
              return ListTile(
                title: Text(entry.book.title),
                subtitle: Text(entryLabel(entry)),
                trailing: const WpGlyph(Icons.chevron_right),
                onTap: () => entry.book.recorded
                    ? unawaited(playBook(c, widget.session, entry.book))
                    : widget.read!(entry.book),
              );
            },
          ),
        )
      : CoverGrid(widget.session, books, widget.open, framed: true);

  Widget footing(double below, {bool more = true}) => SliverToBoxAdapter(
    child: Center(
      child: Padding(
        padding: EdgeInsets.fromLTRB(24, 24, 24, below),
        child: loading
            ? const CircularProgressIndicator.adaptive()
            : problem != null
            ? Notice(humanError(problem!), retry: load)
            : grouping
            ? const SizedBox.shrink()
            : status == 'saved'
            ? dropped
                  ? Notice(context.words.settingsDownloadsDropped)
                  : saved.isEmpty
                  ? Notice(context.words.clientNoSavedBooksTurnOnKeepOn)
                  : const SizedBox.shrink()
            : books.isEmpty
            ? arriving != null
                  ? Notice(
                      arrivingTitle(context.words, arriving!),
                      retry: arriving!.isLoading ? null : load,
                    )
                  : Notice(context.words.notesNoBooks)
            : more && cursor != null
            ? action(context.words.libraryShowMore, Icons.expand_more, load)
            : const SizedBox.shrink(),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) => LooksAgain(
    arriving: widget.session.offline ? null : arriving,
    shown: (books.length, syncing?['done']),
    look: lookAgain,
    child: widget.frame?.call(this) ?? Builder(builder: page),
  );

  Widget page(BuildContext context) {
    final d = displayOf(context);
    final inset = libraryInset(context);
    final w = context.words;
    if (widget.only != null) {
      return Subpage.flowing(
        switch (status) {
          'all' => w.libraryBooks,
          'shelves' when d.mobile && !d.short => w.libraryCollections,
          _ => libraryFilters(w)[status]!,
        },
        (context) => LibraryGround(
          CustomScrollView(
            controller: scroll,
            slivers: [
              const SliverToBoxAdapter(child: HeadingRoom()),
              SliverToBoxAdapter(child: gap(12)),
              results(d),
              footing(24),
              const SliverToBoxAdapter(child: CollectionClearance()),
            ],
          ),
        ),
        actions: [
          LibraryArranger(
            counts: tally(d),
            selected: status,
            sort: sort,
            select: choose,
            order: arrange,
          ),
        ],
      );
    }
    final directory = d.mobile && status == 'all' && sort == 'added';
    final shelf = directory && books.length > 3;
    void showBooks() => browse('all');
    final rows = <(String, IconData, VoidCallback)>[
      if (directory) ...[
        if (books.isNotEmpty)
          (w.libraryBooks, Icons.auto_stories_outlined, showBooks),
        if (!widget.session.offline && books.isNotEmpty) ...[
          (
            w.libraryAuthors,
            Icons.person_outline,
            () => group(GroupType.author),
          ),
          (
            w.librarySeries,
            Icons.format_list_bulleted,
            () => group(GroupType.series),
          ),
        ],
        if (widget.read != null && (savedCount ?? 0) > 0)
          (w.libraryFilterSaved, Icons.bookmark_outline, () => browse('saved')),
      ],
    ];
    final portrait = d.mobile && !d.short;
    final controls = LibraryControls(
      counts: tally(d),
      selected: status,
      sort: sort,
      opens: directory,
      select: directory ? browse : choose,
      order: arrange,
      group: group,
    );
    return ReachTop(
      heading: portrait
          ? Padding(
              padding: EdgeInsets.fromLTRB(inset, 7, inset, 6),
              child: controls,
            )
          : null,
      (context, above) => CustomScrollView(
        clipBehavior: portrait ? Clip.none : Clip.hardEdge,
        controller: scroll,
        slivers: [
          if (above > 0) SliverToBoxAdapter(child: SizedBox(height: above)),
          SliverPadding(
            padding: EdgeInsets.fromLTRB(
              inset,
              d.couch
                  ? 2
                  : d.short
                  ? 4
                  : d.mobile
                  ? 0
                  : d.browserTools
                  ? 6
                  : (20 - d.top).clamp(2, 20).toDouble(),
              inset,
              d.couch
                  ? 24
                  : d.mobile
                  ? 18
                  : d.browserTools
                  ? 18
                  : 28,
            ),
            sliver: SliverToBoxAdapter(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (!portrait) controls,
                  if (rows.isNotEmpty) ...[
                    gap(d.short ? 4 : 19),
                    for (final (i, (title, icon, open)) in rows.indexed)
                      DirectoryRow(title, icon, open, i < rows.length - 1),
                  ],
                  if (directory && books.isNotEmpty) ...[
                    gap(d.short ? 12 : 19),
                    if (!shelf)
                      text(
                        w.libraryRecentlyAddedHeading,
                        25,
                        bold: true,
                        tracking: -.6,
                        phone: PhoneText.heading,
                      ),
                  ],
                  if (syncing case final Json progress)
                    Padding(
                      padding: const EdgeInsets.only(top: 10),
                      child: text(
                        context.words.librarySyncing(
                          progress['done'] ?? 0,
                          progress['total'] ?? 0,
                        ),
                        d.couch ? 22 : 13,
                        color: muted,
                      ),
                    )
                  else if (arriving case final late? when books.isNotEmpty)
                    Padding(
                      padding: const EdgeInsets.only(top: 10),
                      child: text(
                        arrivingTitle(w, late),
                        d.couch ? 22 : 13,
                        color: muted,
                      ),
                    ),
                ],
              ),
            ),
          ),
          if (shelf)
            SliverToBoxAdapter(
              child: BookShelf(
                widget.session,
                (
                  title: w.libraryRecentlyAdded,
                  builtIn: 'recent',
                  books: books,
                  reason: null,
                ),
                widget.open,
                seeAll: showBooks,
                linkJackets: true,
                doubleRow: true,
              ),
            )
          else
            results(d),
          if (books.isEmpty &&
              problem == null &&
              status == 'all' &&
              !widget.session.offline)
            SliverFillRemaining(
              hasScrollBody: false,
              child: Padding(
                padding: EdgeInsets.fromLTRB(24, 24, 24, d.mobile ? 142 : 48),
                child: Center(
                  child: FutureBuilder(
                    future: widget.session.home,
                    builder: (_, result) => LibraryNotice(
                      widget.session,
                      home: result.data,
                      failed: !loading && arriving == null && result.hasError,
                      patient: loading && arriving == null,
                      arriving: loading ? Arrival.loading : arriving,
                    ),
                  ),
                ),
              ),
            )
          else
            footing(
              portrait
                  ? PhoneChrome.clearanceOf(context) + 20
                  : d.mobile
                  ? 152
                  : 118,
              more: !shelf,
            ),
        ],
      ),
    );
  }
}
