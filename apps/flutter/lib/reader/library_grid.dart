import 'library_controls.dart';
import 'speech_prompt.dart';
import 'i18n/language.dart';
import '../data/api.dart';
import 'collections/shelf_index.dart';
import 'download_controls.dart';
import '../data/offline/saved_copy.dart';
import 'dart:async';
import '../data/browse.dart';
import 'cover_grid.dart';
import 'search_groups.dart';
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'package:flutter/services.dart';
import 'components.dart';
import 'library_session.dart';
import 'shelves.dart';

class LibraryGrid extends StatefulWidget {
  const LibraryGrid(
    this.session,
    this.open, {
    super.key,
    this.read,
    this.autofocus = false,
    this.onSearch,
    this.initialQuery = '',
  });
  final LibrarySession session;
  final BookAction open;
  final BookAction? read;
  final bool autofocus;
  final ValueChanged<String?>? onSearch;
  final String initialQuery;
  @override
  State<LibraryGrid> createState() => _LibraryGrid();
}

class _LibraryGrid extends State<LibraryGrid> {
  final search = TextEditingController();
  late bool searching = widget.autofocus || widget.initialQuery.isNotEmpty;
  int facetsVersion = 0;
  int? shelfCount, listCount, savedCount;
  Map<String, int> counts = {};
  Json? syncing;
  int? total;

  // Optional collections can fail independently of the catalogue page.
  Future<void> facets() async {
    final run = ++facetsVersion;
    Future<void> read(
      Future<int> Function() query,
      ValueChanged<int> commit,
    ) async {
      try {
        final count = await query();
        if (mounted && run == facetsVersion) setState(() => commit(count));
      } on Exception {
        /* Keep the last successful count. */
      }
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
  Matches? related;
  String currentQuery = '';
  bool loading = false;
  Object? problem;
  Timer? timer;
  @override
  void initState() {
    super.initState();
    widget.session.addListener(refresh);
    scroll.addListener(more);
    unawaited(facets());
    if (widget.initialQuery.isNotEmpty) {
      search.text = widget.initialQuery;
      reset(notify: false);
    } else {
      load();
    }
  }

  @override
  void dispose() {
    widget.session.removeListener(refresh);
    timer?.cancel();
    search.dispose();
    scroll.dispose();
    super.dispose();
  }

  void more() {
    if (!loading &&
        problem == null &&
        cursor != null &&
        scroll.position.extentAfter < 600) {
      load();
    }
  }

  void refresh() {
    unawaited(facets());
    if (currentQuery != search.text.trim() || books.isEmpty) {
      reset();
      return;
    }
    // Keep the old grid and its scroll extent until a replacement page arrives.
    final version = ++generation;
    timer?.cancel();
    if (currentQuery.isNotEmpty && status == 'all') {
      unawaited(match(currentQuery, version));
    }
    load(replace: true);
  }

  void reset({bool notify = true}) {
    timer?.cancel();
    currentQuery = search.text.trim();
    if (mounted && notify) {
      widget.onSearch?.call(searching ? currentQuery : null);
    }
    related = null;
    if (currentQuery.isNotEmpty && status == 'all') {
      unawaited(match(currentQuery, generation + 1));
    }
    generation++;
    cursor = null;
    books.clear();
    saved = [];
    index = null;
    problem = null;
    if (scroll.hasClients) scroll.jumpTo(0);
    load();
  }

  Future<void> match(String q, int version) async {
    try {
      final v = await widget.session.browse.search(q);
      if (mounted && version == generation && q == search.text.trim()) {
        setState(() => related = v);
      }
    } catch (_) {
      /* A search index outage must not block the paged shelf. */
    }
  }

  void suggest(String query) {
    search.value = TextEditingValue(
      text: query,
      selection: TextSelection.collapsed(offset: query.length),
    );
    reset();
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
        final query = currentQuery.toLowerCase();
        saved = entries
            .where(
              (e) =>
                  !e.automatic &&
                  [
                    e.book.title,
                    ?e.book.author,
                  ].any((value) => value.toLowerCase().contains(query)),
            )
            .toList();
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
          query: currentQuery,
          status: status,
          sort: sort,
        );
        if (!mounted || generation != version) return;
        if (next == null && currentQuery.isEmpty) {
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
    } catch (e) {
      if (version == generation) problem = e;
    } finally {
      if (mounted && version == generation) setState(() => loading = false);
    }
  }

  void group(GroupType t) => showPage<void>(
    context,
    GroupIndex(widget.session, widget.open, t),
    location: ReaderLocation([
      t == GroupType.author ? 'authors' : 'series',
    ], t == GroupType.author ? 'Authors' : 'Series'),
  );

  void changeSearch(bool next) {
    searching = next;
    status = 'all';
    if (!next) search.clear();
    reset();
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final inset = libraryInset(context);
    return CustomScrollView(
      controller: scroll,
      slivers: [
        SliverPadding(
          padding: EdgeInsets.fromLTRB(
            inset,
            d.couch
                ? 74
                : d.short
                ? 4
                : d.mobile
                ? 14
                : 2,
            inset,
            d.couch
                ? 58
                : d.mobile
                ? 18
                : 28,
          ),
          sliver: SliverToBoxAdapter(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (searching)
                  Row(
                    children: [
                      Expanded(
                        child: TextField(
                          controller: search,
                          inputFormatters: [
                            LengthLimitingTextInputFormatter(100),
                          ],
                          autofocus: true,
                          onChanged: (_) {
                            timer?.cancel();
                            setState(() => related = null);
                            timer = Timer(
                              const Duration(milliseconds: 240),
                              reset,
                            );
                          },
                          textInputAction: TextInputAction.search,
                          onSubmitted: (_) {
                            timer?.cancel();
                            reset();
                          },
                          decoration: InputDecoration(
                            suffixIcon: search.text.isEmpty
                                ? null
                                : IconButton(
                                    tooltip: context.words.notesClearSearch,
                                    icon: const Icon(Icons.close),
                                    onPressed: () => suggest(''),
                                  ),
                            prefixIcon: d.couch
                                ? SpeechPrompt(
                                    context.words.tvSearchVoice,
                                    (line) => suggest(
                                      line.characters.take(100).toString(),
                                    ),
                                    tv: true,
                                  )
                                : const Icon(Icons.search),
                            hintText: context.words.librarySearchYourLibrary,
                          ),
                        ),
                      ),

                      gap(8),
                      circle(
                        context.words.commonCancel,
                        Icons.close,
                        () => changeSearch(false),
                        size: d.couch ? 68 : 46,
                      ),
                    ],
                  )
                else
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
                    search: () => changeSearch(true),
                    group: group,
                  ),
                if (syncing case final Json progress when !searching)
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
        if (related case final Matches matches)
          SliverToBoxAdapter(
            child: RelatedMatches(
              widget.session,
              widget.open,
              matches,
              suggest,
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
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () => widget.read!(entry.book),
                );
              },
            ),
          )
        else
          CoverGrid(widget.session, books, widget.open),
        SliverToBoxAdapter(
          child: Center(
            child: Padding(
              padding: const EdgeInsets.all(24),
              child: loading
                  ? const CircularProgressIndicator.adaptive()
                  : problem != null
                  ? Notice(humanError(problem!), retry: load)
                  : grouping
                  ? const SizedBox.shrink()
                  : status == 'saved'
                  ? saved.isEmpty
                        ? Notice(context.words.clientNoSavedBooksTurnOnKeepOn)
                        : const SizedBox.shrink()
                  : books.isEmpty
                  ? Notice(context.words.notesNoBooks)
                  : cursor != null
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
    );
  }
}
