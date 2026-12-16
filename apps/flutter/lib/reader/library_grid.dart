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
  final ValueChanged<String>? onSearch;
  final String initialQuery;
  @override
  State<LibraryGrid> createState() => _LibraryGrid();
}

class _LibraryGrid extends State<LibraryGrid> {
  final search = TextEditingController();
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
      widget.onSearch?.call(currentQuery);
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
        if (sort != 'added') saved.sort((a, b) => label(a).compareTo(label(b)));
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
        replacement.addAll(page.books);
        if (page.cursor == next || page.books.isEmpty) {
          next = null;
          break;
        }
        next = page.cursor;
      } while (replace && next != null && replacement.length < books.length);
      if (replace) books.clear();
      books.addAll(replacement);
      cursor = next;
    } catch (e) {
      if (version == generation) problem = e;
    } finally {
      if (mounted && version == generation) setState(() => loading = false);
    }
  }

  Widget menu(
    String label,
    IconData icon,
    Map<String, String> entries,
    String selected,
    ValueChanged<String> choose,
  ) => PopupMenuButton<String>(
    tooltip: label,
    icon: Icon(
      icon,
      color: selected == entries.keys.first
          ? Tones.of(context).ink
          : Tones.of(context).accent,
    ),
    initialValue: selected,
    onSelected: (s) {
      choose(s);
      reset();
    },
    itemBuilder: (_) => [
      for (final e in entries.entries)
        CheckedPopupMenuItem(
          value: e.key,
          checked: e.key == selected,
          child: Text(e.value),
        ),
    ],
  );
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    return CustomScrollView(
      controller: scroll,
      slivers: [
        SliverPadding(
          padding: EdgeInsets.fromLTRB(d.inset, 18, d.inset, 22),
          sliver: SliverToBoxAdapter(
            child: Row(
              children: [
                if (grouping)
                  Expanded(
                    child: Text(
                      status == 'lists'
                          ? context.words.settingsFeatureLists
                          : context.words.libraryFilterShelves,
                      style: TextStyle(fontSize: d.couch ? 32 : 24),
                    ),
                  )
                else
                  Expanded(
                    child: TextField(
                      controller: search,
                      inputFormatters: [LengthLimitingTextInputFormatter(100)],
                      autofocus: widget.autofocus,
                      onChanged: (_) {
                        timer?.cancel();
                        setState(() => related = null);
                        timer = Timer(const Duration(milliseconds: 240), reset);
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
                menu(
                  'Reading status',
                  Icons.tune,
                  {
                    'all': 'All books',
                    if (widget.read != null && widget.session.downloads != null)
                      'saved': 'Saved',
                    if (widget.read != null) ...{
                      'shelves': 'Shelves',
                      'lists': 'Lists',
                    },
                    'reading': 'Reading',
                    'unread': 'Unread',
                    'finished': 'Finished',
                  },
                  status,
                  (s) {
                    status = s;
                    if (grouping) search.clear();
                  },
                ),
                if (!grouping)
                  menu(
                    'Sort books',
                    Icons.sort,
                    {
                      'added': 'Recently added',
                      'title': 'Title',
                      'author': 'Author',
                    },
                    sort,
                    (s) => sort = s,
                  ),
              ],
            ),
          ),
        ),
        if (!grouping && search.text.isEmpty)
          SliverToBoxAdapter(
            child: Padding(
              padding: EdgeInsets.fromLTRB(d.inset, 0, d.inset, 20),
              child: Wrap(
                spacing: 10,
                runSpacing: 8,
                children: [
                  for (final t in GroupType.values)
                    action(
                      t == GroupType.author
                          ? context.words.libraryAuthors
                          : context.words.librarySeries,
                      null,
                      () => showPage<void>(
                        context,
                        GroupIndex(widget.session, widget.open, t),
                        location: ReaderLocation([
                          t == GroupType.author ? 'authors' : 'series',
                        ], t == GroupType.author ? 'Authors' : 'Series'),
                      ),
                      tv: d.couch,
                      arrow: true,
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
