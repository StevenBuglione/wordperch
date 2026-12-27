import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../domain/shelf_draft.dart';
import '../../kit.dart';
import '../account_controls.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../cover_grid.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../search/library_answers.dart';
import '../search/library_find.dart';
import '../settings/heading.dart';
import '../shelves.dart';
import '../wide/arrows.dart';
import '../wide/column.dart';
import '../wide/find_field.dart';
import 'arrange.dart';
import 'shelf_editor.dart';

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
  bool busy = false;
  int? total;
  int wpm = 0;
  String? cursor;
  int revision = 0;
  late final find = LibraryFind(
    widget.session,
    within: widget.list
        ? FindIn.books(books)
        : FindIn.shelf('all', shelf: widget.id),
  );

  @override
  void initState() {
    super.initState();
    find.addListener(_found);
  }

  @override
  void dispose() {
    find.dispose();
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
      shelf?['kind'] == 'smart'
          ? context.words.clientDeleteThisSmartShelf
          : context.words.clientDeleteThisCollection,
      context.words.clientItsBooksStayInYourLibrary,
      context.words.settingsDelete,
    );
    if (!ok || !mounted || busy) return;
    setState(() => busy = true);
    try {
      await widget.session.shelves.remove(widget.id);
      widget.session.refresh();
      if (mounted) Navigator.pop(context);
    } on Object catch (e) {
      if (mounted) {
        setState(() => busy = false);
        toast(context, humanError(e));
      }
    }
  }

  Future<void> edit() async {
    final saved = await showPage<Json>(
      context,
      ShelfEditor(widget.session, shelf!['kind'] == 'smart', original: shelf),
    );
    if (mounted && saved != null) await load();
  }

  Future<void> arrange() async {
    await showPage<void>(
      context,
      Arrange(widget.session, collection: widget.id),
    );
    if (mounted) await load();
  }

  String empty(Json info) {
    if (widget.list) return 'No books in this list.';
    if (info['kind'] == 'smart') {
      return 'Nothing matches yet. Books that match these rules show here as your library and reading change.';
    }
    if ((info['books'] as int? ?? 0) > 0) {
      return 'This collection holds books from libraries you can’t see.';
    }
    if (info['mine'] == false) return 'No books yet.';
    return widget.session.api.isDisplay
        ? 'Add books on your phone, tablet or browser.'
        : 'Choose Add to collection from a book’s menu.';
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final info = shelf;
    final canEdit =
        info != null &&
        !widget.list &&
        !widget.session.api.isDisplay &&
        info['mine'] != false;
    final finds = d.abreast && info != null && (total ?? 0) > 0;
    return Subpage.flowing(
      (info?[widget.list ? 'title' : 'name'] as String?) ?? widget.title,
      (context) => CustomScrollView(
        slivers: [
          const SliverToBoxAdapter(child: HeadingRoom()),
          if (info != null)
            SliverPadding(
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
                        '$total ${total == 1 ? 'book' : 'books'}',
                        if (info['kind'] == 'smart')
                          ShelfDraft(true, original: info).summary,
                        if (info['owner'] != null)
                          'Shared by ${info['owner']}'
                        else if (info['shared'] == true)
                          'Shared with your household',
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
                          action(
                            context.words.libraryHomeEdit,
                            Icons.edit_outlined,
                            edit,
                          ),
                          if ((info['books'] as int? ?? 0) > 1)
                            action(
                              context.words.libraryShelfArrange,
                              Icons.swap_vert,
                              arrange,
                            ),
                          action(
                            context.words.settingsDelete,
                            Icons.delete_outline,
                            delete,
                          ),
                        ],
                      ),
                    ],
                    if (finds) ...[
                      gap(18),
                      SizedBox(
                        width: 340,
                        child: FindField(
                          findHint(context.words, find.within),
                          field: find.input,
                          glass: false,
                          changed: find.type,
                          entered: () => find.type(find.input.text, now: true),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ),
          if (finds && find.searching)
            ArrowReach(LibraryAnswers(widget.session, find, widget.open))
          else ...[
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
                          retry: () =>
                              load(more: books.isNotEmpty && cursor != null),
                        )
                      : cursor != null
                      ? action(
                          context.words.libraryShowMore,
                          Icons.expand_more,
                          () => load(more: true),
                        )
                      : books.isEmpty && info != null
                      ? Notice(empty(info))
                      : const SizedBox.shrink(),
                ),
              ),
            ),
          ],
          const SliverToBoxAdapter(child: CollectionClearance()),
        ],
      ),
    );
  }
}
