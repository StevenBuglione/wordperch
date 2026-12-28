import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../domain/chat_projects.dart';
import '../../domain/shelf_draft.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/leave_page.dart';
import '../account_controls.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../cover_grid.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../search/find_page.dart';
import '../search/library_answers.dart';
import '../search/library_find.dart';
import '../settings/heading.dart';
import '../shelves.dart';
import '../wide/arrows.dart';
import '../wide/column.dart';
import '../wide/find_field.dart';
import 'arrange.dart';
import 'shelf_editor.dart';
import 'shelf_words.dart';

class ShelfPageView extends StatefulWidget {
  const ShelfPageView(
    this.session,
    this.open,
    this.id,
    this.title, {
    super.key,
    this.list = false,
  });
  final LibrarySession session;
  final BookAction open;
  final String id, title;
  final bool list;
  @override
  State<ShelfPageView> createState() => _ShelfPageView();
}

class _ShelfPageView extends State<ShelfPageView> {
  final books = <CatalogBook>[];
  Json? shelf;
  Object? failure;
  bool busy = false, projects = false;
  int? total;
  int wpm = 0;
  String? cursor;
  int revision = 0;
  final scroll = ScrollController();
  late final find = LibraryFind(
    widget.session,
    list: scroll,
    within: widget.list
        ? FindIn.books(books)
        : FindIn.shelf('all', shelf: widget.id, shown: books),
  );

  @override
  void initState() {
    super.initState();
    find.addListener(_found);
    unawaited(_ask());
  }

  @override
  void dispose() {
    find.dispose();
    scroll.dispose();
    super.dispose();
  }

  void _found() => setState(() {});

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final pace = StyleScope.pace(context).wpm;
    if (wpm != pace) {
      wpm = pace;
      unawaited(load());
    }
  }

  Future<void> load({bool more = false}) async {
    final version = ++revision;
    setState(() {
      busy = true;
      failure = null;
    });
    try {
      final repo = widget.session.shelves;
      final info = more
          ? shelf!
          : widget.list
          ? await repo.list(widget.id)
          : await repo.info(widget.id);
      if (!mounted || version != revision) return;
      final page = widget.list
          ? null
          : await widget.session.catalog.page(
              shelf: widget.id,
              sort: 'shelf',
              cursor: more ? cursor : null,
              wpm: wpm,
            );
      if (!mounted || version != revision) return;
      if (!more) books.clear();
      shelf = info;
      books.addAll(page?.books ?? booksIn(info, 'books'));
      total = page?.total ?? books.length;
      cursor =
          page == null || page.books.isEmpty || more && page.cursor == cursor
          ? null
          : page.cursor;
    } on Object catch (e) {
      if (version == revision) failure = e;
    } finally {
      if (mounted && version == revision) setState(() => busy = false);
    }
  }

  Future<void> delete() async {
    final ok = await confirmChange(
      context,
      (w) => shelf?['kind'] == 'smart'
          ? w.clientDeleteThisSmartShelf
          : w.clientDeleteThisCollection,
      (w) => w.clientItsBooksStayInYourLibrary,
      (w) => w.settingsDelete,
    );
    if (!ok || !mounted || busy) return;
    setState(() => busy = true);
    try {
      await holdPage(context, () => widget.session.shelves.remove(widget.id));
      widget.session.refresh();
      if (mounted) leavePage(context);
    } on Object catch (e) {
      if (mounted) {
        setState(() => busy = false);
        toast(context, humanError(e));
      }
    }
  }

  Future<void> _start() async {
    if (busy) return;
    if (cursor != null && books.length < ChatProject.mostBooks) {
      await load(more: true);
    }
    if (!mounted) return;
    widget.session.startProject?.call(
      shelf?['name'] as String? ?? widget.title,
      books.take(ChatProject.mostBooks).toList(),
    );
  }

  Future<void> _more(
    BuildContext context, {
    required bool starts,
    required bool deletes,
  }) async {
    final w = context.words;
    final start = await showGlassMenu<bool>(
      context,
      dismiss: w.commonClose,
      items: [
        if (starts)
          GlassMenuItem(true, w.aiProjectStart, Icons.chat_bubble_outline),
        if (deletes)
          GlassMenuItem(
            false,
            w.settingsDelete,
            Icons.delete_outline,
            destructive: true,
          ),
      ],
    );
    if (start == null || !mounted) return;
    await (start ? _start() : delete());
  }

  List<Widget> _actions(BuildContext context) {
    final starts = projects && books.isNotEmpty;
    final deletes = !busy && _mine;
    if (!starts && !deletes) return const [];
    return [
      GlassSurface(
        child: Builder(
          builder: (anchor) => circle(
            context.words.libraryMore,
            Icons.more_horiz,
            () => unawaited(_more(anchor, starts: starts, deletes: deletes)),
            flat: true,
          ),
        ),
      ),
    ];
  }

  bool get _mine =>
      shelf != null &&
      !widget.list &&
      !widget.session.api.isDisplay &&
      shelf!['mine'] != false;

  Future<void> _ask() async {
    final keeps = await widget.session.keepsProjects();
    if (mounted && keeps) setState(() => projects = true);
  }

  Future<void> edit() async {
    final saved = await showPage<Json>(
      context,
      CollectionDock.beside(
        context,
        ShelfEditor(widget.session, shelf!['kind'] == 'smart', original: shelf),
      ),
    );
    if (mounted && saved != null) await load();
  }

  Future<void> arrange() async {
    await showPage<void>(
      context,
      CollectionDock.beside(
        context,
        Arrange(widget.session, collection: widget.id),
      ),
    );
    if (mounted) await load();
  }

  String empty(Json info) {
    final w = context.words;
    if (widget.list) return w.libraryReadingListEmpty;
    if (info['kind'] == 'smart') {
      return '${w.libraryShelfNoMatch}. ${w.libraryShelfNoMatchNote}';
    }
    if ((info['books'] as int? ?? 0) > 0) {
      return w.libraryShelfNoneToOpenNote;
    }
    if (info['mine'] == false) return w.libraryNoBooksYet;
    return widget.session.api.isDisplay
        ? w.libraryShelfEmptyTv
        : w.libraryShelfEmptyNote;
  }

  Widget _facts(BuildContext context, Json info, {Widget? field}) {
    final d = displayOf(context);
    final words = context.words;
    final canEdit = _mine;
    return SliverPadding(
      padding: EdgeInsets.symmetric(
        horizontal: d.abreast ? WideColumn.side(context) : d.inset,
        vertical: 16,
      ),
      sliver: SliverToBoxAdapter(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              [
                if (total case final count?) words.settingsBooks(count, count),
                if (info['kind'] == 'smart')
                  shelfRules(words, ShelfDraft(true, original: info)),
                if (info['owner'] != null)
                  words.libraryShelfSharedBy(info['owner'])
                else if (info['shared'] == true)
                  words.libraryShelfSharedHousehold,
              ].join(' · '),
              style: TextStyle(fontSize: d.couch ? 22 : 15),
            ),
            if (info['description'] case final String description)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(description),
              ),
            if (canEdit && !busy) ...[
              gap(14),
              Wrap(
                spacing: 10,
                runSpacing: 8,
                children: [
                  action(words.libraryHomeEdit, Icons.edit_outlined, edit),
                  if ((info['books'] as int? ?? 0) > 1)
                    action(words.libraryShelfArrange, Icons.swap_vert, arrange),
                ],
              ),
            ],
            if (field != null) ...[gap(18), field],
          ],
        ),
      ),
    );
  }

  List<Widget> _shown(BuildContext context) => [
    CoverGrid(widget.session, books, widget.open, framed: true),
    SliverToBoxAdapter(
      child: Center(
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: busy
              ? const CircularProgressIndicator.adaptive()
              : failure != null
              ? Notice(
                  humanError(failure!),
                  retry: () => load(more: books.isNotEmpty && cursor != null),
                )
              : cursor != null
              ? action(
                  context.words.libraryShowMore,
                  Icons.expand_more,
                  () => load(more: true),
                )
              : books.isEmpty && shelf != null
              ? Notice(empty(shelf!))
              : const SizedBox.shrink(),
        ),
      ),
    ),
  ];

  Widget _wide(BuildContext context, String? hint) => CustomScrollView(
    slivers: [
      const SliverToBoxAdapter(child: HeadingRoom()),
      if (shelf case final info?)
        _facts(
          context,
          info,
          field: hint == null
              ? null
              : SizedBox(
                  width: 340,
                  child: FindField(
                    hint,
                    field: find.input,
                    glass: false,
                    changed: find.type,
                    entered: () => find.type(find.input.text, now: true),
                  ),
                ),
        ),
      if (hint != null && find.searching)
        ArrowReach(LibraryAnswers(widget.session, find, widget.open))
      else
        ..._shown(context),
      const SliverToBoxAdapter(child: CollectionClearance()),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final info = shelf;
    final hint = d.couch || info == null || (total ?? 0) == 0
        ? null
        : findHint(context.words, find.within);
    return Subpage.flowing(
      (_) => (info?[widget.list ? 'title' : 'name'] as String?) ?? widget.title,
      actions: _actions(context),
      (context) => d.couch || d.abreast
          ? _wide(context, hint)
          : FindPage(
              widget.session,
              find,
              widget.open,
              hint: hint,
              top: const HeadingRoom(),
              bottom: const CollectionClearance(),
              slivers: [
                if (info != null) _facts(context, info),
                ..._shown(context),
              ],
            ),
    );
  }
}
