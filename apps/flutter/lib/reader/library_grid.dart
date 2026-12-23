import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/browse.dart';
import '../data/catalog.dart';
import '../data/offline/saved_copy.dart';
import '../kit.dart';
import '../ui/navigation_mark.dart';
import '../ui/wp_glyph.dart';
import 'collection_chrome.dart';
import 'collections/shelf_index.dart';
import 'components.dart';
import 'cover_grid.dart';
import 'download_controls.dart';
import 'i18n/language.dart';
import 'library_controls.dart';
import 'library_notice.dart';
import 'library_session.dart';
import 'page_top.dart';
import 'search_groups.dart';
import 'shelves.dart';

class LibraryGrid extends StatefulWidget {
  const LibraryGrid(this.session, this.open, {super.key, this.read});
  final LibrarySession session;
  final BookAction open;
  final BookAction? read;
  @override
  State<LibraryGrid> createState() => _LibraryGrid();
}

class _LibraryGrid extends State<LibraryGrid> {
  bool allBooks = false;
  int facetsVersion = 0;
  int? shelfCount, listCount, savedCount;
  Map<String, int> counts = {};
  Json? syncing;
  int? total;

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
          () async =>
              (await local.books.list()).where((v) => !v.automatic).length,
          (n) => savedCount = n,
        ),
    ]);
  }

  final scroll = ScrollController();
  String status = 'all', sort = 'added';
  final books = <CatalogBook>[];
  Json? index;
  bool get grouping => status == 'lists' || status == 'shelves';
  List<SavedEntry> saved = [];
  String? cursor;
  int generation = 0;
  bool loading = false;
  Object? problem;
  @override
  void initState() {
    super.initState();
    widget.session.addListener(refresh);
    scroll.addListener(more);
    unawaited(facets());
    unawaited(load());
  }

  @override
  void dispose() {
    widget.session.removeListener(refresh);
    scroll.dispose();
    super.dispose();
  }

  void more() {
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
    generation++;
    unawaited(load(replace: true));
  }

  void reset() {
    generation++;
    cursor = null;
    books.clear();
    saved = [];
    index = null;
    problem = null;
    if (scroll.hasClients) scroll.jumpTo(0);
    unawaited(load());
  }

  Future<void> load({bool replace = false}) async {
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
        final entries = await widget.session.downloads!.books.list();
        if (!mounted || generation != version) return;
        saved = entries.where((e) => !e.automatic).toList();
        String label(SavedEntry e) =>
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
      final replacement = <CatalogBook>[];
      do {
        final page = await widget.session.catalog.page(
          cursor: next,
          status: status,
          sort: sort,
        );
        if (!mounted || generation != version) return;
        if (next == null) {
          if (status == 'all') total = page.total;
          if (page.counts.isNotEmpty) counts = page.counts;
          syncing = page.syncing;
        }
        replacement.addAll(page.books);
        if (page.cursor == next || page.books.isEmpty) {
          next = null;
          break;
        }
        next = page.cursor;
      } while (replace && next != null && replacement.length < books.length);
      if (replace) books.clear();
      final seen = books.map((b) => b.id).toSet();
      books.addAll(replacement.where((b) => seen.add(b.id)));
      cursor = next;
    } on Object catch (e) {
      if (version == generation) problem = e;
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

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final inset = libraryInset(context);
    final directory =
        d.mobile && status == 'all' && sort == 'added' && !allBooks;
    final shelf = directory && books.length > 3;
    void showBooks() => setState(() => allBooks = true);
    final w = context.words;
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
          (
            w.libraryFilterSaved,
            Icons.bookmark_outline,
            () {
              status = 'saved';
              reset();
            },
          ),
      ] else if (allBooks &&
          d.mobile &&
          !d.short &&
          status == 'all' &&
          sort == 'added')
        (
          w.libraryLibrary,
          Icons.arrow_back_ios_new,
          () => setState(() => allBooks = false),
        ),
    ];
    final portrait = d.mobile && !d.short;
    return ReachTop(
      (context, above) => CustomScrollView(
        clipBehavior: portrait ? Clip.none : Clip.hardEdge,
        controller: scroll,
        slivers: [
          if (above > 0) StatusRoom(above),
          SliverPadding(
            padding: EdgeInsets.fromLTRB(
              inset,
              d.couch
                  ? 2
                  : d.short
                  ? 4
                  : d.mobile
                  ? 7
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
                  LibraryControls(
                    counts: {
                      'all': counts['all'] ?? total,
                      for (final id in ['reading', 'unread', 'finished'])
                        id: counts[id],
                      if (!d.couch &&
                          widget.read != null &&
                          ((savedCount ?? 0) > 0 || status == 'saved'))
                        'saved': savedCount,
                      if ((listCount ?? 0) > 0 || status == 'lists')
                        'lists': listCount,
                      if (!d.couch ||
                          (shelfCount ?? 0) > 0 ||
                          status == 'shelves')
                        'shelves': shelfCount == 0 ? null : shelfCount,
                    },
                    selected: status,
                    sort: sort,
                    select: (id) {
                      if (status == id) return;
                      status = id;
                      reset();
                    },
                    order: (value) {
                      if (value == sort) return;
                      sort = value;
                      reset();
                    },
                    group: group,
                  ),
                  if (rows.isNotEmpty) ...[
                    gap(d.short ? 4 : 19),
                    for (final (i, (title, icon, open)) in rows.indexed)
                      _DirectoryRow(title, icon, open, i < rows.length - 1),
                  ],
                  if (directory && books.isNotEmpty) ...[
                    gap(d.short ? 12 : 19),
                    if (!shelf)
                      text(
                        w.libraryRecentlyAddedHeading,
                        25,
                        bold: true,
                        tracking: -.6,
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
                    ),
                ],
              ),
            ),
          ),
          if (grouping && index != null)
            ShelfIndex(
              widget.session,
              widget.open,
              index!,
              lists: status == 'lists',
            )
          else if (status == 'saved')
            SliverPadding(
              padding: EdgeInsets.symmetric(horizontal: d.inset),
              sliver: SliverList.builder(
                itemCount: saved.length,
                itemBuilder: (c, i) {
                  final entry = saved[i];
                  return ListTile(
                    title: Text(entry.book.title),
                    subtitle: Text(entryLabel(entry)),
                    trailing: const WpGlyph(Icons.chevron_right),
                    onTap: () => widget.read!(entry.book),
                  );
                },
              ),
            )
          else if (shelf)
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
            CoverGrid(widget.session, books, widget.open),
          if (books.isEmpty &&
              !loading &&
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
                      failed: result.hasError,
                    ),
                  ),
                ),
              ),
            )
          else
            SliverToBoxAdapter(
              child: Center(
                child: Padding(
                  padding: EdgeInsets.fromLTRB(
                    24,
                    24,
                    24,
                    d.mobile ? 152 : 118,
                  ),
                  child: loading
                      ? const CircularProgressIndicator.adaptive()
                      : problem != null
                      ? Notice(humanError(problem!), retry: load)
                      : grouping
                      ? const SizedBox.shrink()
                      : status == 'saved'
                      ? saved.isEmpty
                            ? Notice(
                                context.words.clientNoSavedBooksTurnOnKeepOn,
                              )
                            : const SizedBox.shrink()
                      : books.isEmpty
                      ? Notice(context.words.notesNoBooks)
                      : !shelf && cursor != null
                      ? action(
                          context.words.libraryShowMore,
                          Icons.expand_more,
                          load,
                        )
                      : const SizedBox.shrink(),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _DirectoryRow extends StatelessWidget {
  const _DirectoryRow(this.title, this.icon, this.open, this.divider);
  final String title;
  final IconData icon;
  final VoidCallback open;
  final bool divider;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Press(
      title,
      open,
      Row(
        children: [
          NavigationMark(icon, tone.ink, 26),
          gap(16),
          Expanded(
            child: Container(
              constraints: const BoxConstraints(minHeight: 58),
              padding: const EdgeInsets.symmetric(vertical: 10),
              decoration: divider
                  ? BoxDecoration(
                      border: Border(
                        bottom: BorderSide(
                          color: tone.ink.withValues(alpha: .18),
                          width: 1 / MediaQuery.devicePixelRatioOf(context),
                        ),
                      ),
                    )
                  : null,
              child: Row(
                children: [
                  Expanded(child: text(title, 20, tracking: -.4)),
                  gap(6),
                  WpGlyph(
                    Icons.chevron_right,
                    size: 21,
                    color: tone == Tones.contrast
                        ? tone.ink
                        : tone.ink.withValues(alpha: .48),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
      radius: 10,
      grow: false,
    );
  }
}
