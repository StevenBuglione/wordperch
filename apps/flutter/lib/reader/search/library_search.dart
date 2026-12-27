import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../data/offline/platform_store.dart';
import '../../data/offline/storage.dart';
import '../../data/recent_finds.dart';
import '../../data/recent_searches.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../collection_page.dart';
import '../components.dart';
import '../cover_grid.dart';
import '../cover_stage.dart';
import '../front/search_found.dart';
import '../front/search_start.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../notebook_index.dart';
import '../phone_chrome.dart';
import '../rereads.dart';
import '../shelves.dart';
import '../wide/arrows.dart';
import 'phone_header.dart';
import 'result_list.dart';
import 'results_model.dart';
import 'tv_keyboard.dart';

class LibrarySearch extends StatefulWidget {
  const LibrarySearch(
    this.session,
    this.open, {
    required this.initial,
    required this.close,
    required this.back,
    required this.change,
    required this.visit,
    required this.ask,
    this.last,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final void Function(
    CatalogBook book,
    String? href,
    String? quote,
    String? person,
  )
  visit;
  final void Function(CatalogBook? book, String? question) ask;
  final CatalogBook? last;
  final VoidCallback close, back;
  final ValueChanged<String> change;
  final String initial;
  @override
  State<LibrarySearch> createState() => _LibrarySearch();
}

class _LibrarySearch extends State<LibrarySearch> with Rereads<LibrarySearch> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => refresh();

  late final session = widget.session;
  late final input = TextEditingController(text: widget.initial);
  late final model = ResultsModel(
    session.browse,
    NotebookIndex(session.notebook),
    session.reader.canAsk,
    session.api.isDisplay
        ? null
        : RecentSearches(
            platformStore(),
            ownerKey(session.api.server, session.reader.id, display: false),
          ),
    films: session.films.find,
  );
  late final finds = RecentFinds(
    session.api.isDisplay ? null : platformStore(),
    ownerKey(session.api.server, session.reader.id, display: false),
  );
  Timer? _wait;
  CatalogBook? active;
  List<CatalogBook> titles = const [];
  int jump = 0;
  @override
  void initState() {
    super.initState();
    unawaited(model.find(widget.initial.trim()));
    unawaited(home());
    unawaited(finds.load());
  }

  Future<void> home() async {
    try {
      final value = await session.home;
      if (mounted) {
        setState(() {
          active = value.askBook;
          titles = value.titles;
        });
      }
    } on Object catch (_) {}
  }

  void refresh() => unawaited(model.find(input.text.trim(), refresh: true));
  @override
  void dispose() {
    _wait?.cancel();
    input.dispose();
    model.dispose();
    finds.dispose();
    super.dispose();
  }

  void openFound(CatalogBook book) {
    unawaited(finds.add(RecentFind.book(book)));
    widget.open(book);
  }

  void openGroup(CollectionRef group) {
    unawaited(finds.add(RecentFind.group(group)));
    unawaited(showGroup(context, session, widget.open, group.type, group.id));
  }

  void again(RecentFind find) {
    unawaited(finds.add(find));
    if (find.kind == FindKind.book) {
      unawaited(visit({'bookId': find.id}));
      return;
    }
    final type = find.kind == FindKind.author
        ? GroupType.author
        : GroupType.series;
    unawaited(showGroup(context, session, widget.open, type, find.id));
  }

  void changed(String raw, {bool now = false}) {
    _wait?.cancel();
    jump++;
    final value = raw.characters.take(100).toString();
    if (value != input.text) {
      input.value = TextEditingValue(
        text: value,
        selection: TextSelection.collapsed(offset: value.length),
      );
    }
    final term = value.trim();
    if (term == model.query) return;
    void commit() {
      widget.change(term);
      unawaited(model.find(term));
    }

    if (now) {
      commit();
    } else {
      _wait = Timer(
        Duration(milliseconds: session.api.isDisplay ? 350 : 250),
        commit,
      );
    }
  }

  Future<void> visit(Json match, {bool person = false}) async {
    final id = match['bookId'] as String?;
    if (id == null || (person && !session.reader.canAsk)) return;
    final run = ++jump;
    try {
      final book = CatalogBook.fromJson(
        (await session.catalog.details(id))['book'] as Json,
      );
      if (!mounted ||
          run != jump ||
          book.id != id ||
          !TickerMode.valuesOf(context).enabled ||
          ModalRoute.isCurrentOf(context) == false) {
        return;
      }
      final href = match['href'] as String?;
      if (!person && href == null) {
        widget.open(book);
        return;
      }
      widget.visit(
        book,
        href,
        match['quote'] as String?,
        person ? match['name'] as String : null,
      );
    } on Object catch (e) {
      if (mounted && run == jump) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), w = context.words;
    final book = widget.last ?? active;
    final profile = PhoneChrome.accountOf(context);
    final front = profile != null || d.roomy;
    final inset = !front
        ? libraryInset(context)
        : d.short
        ? 16.0
        : d.discoveryEdge;
    Widget padded(Widget sliver) => !front
        ? sliver
        : SliverPadding(
            padding: EdgeInsets.symmetric(horizontal: inset),
            sliver: sliver,
          );
    final results = ListenableBuilder(
      listenable: model,
      builder: (context, _) {
        if (model.waiting) {
          return const SliverToBoxAdapter(
            child: Center(child: CircularProgressIndicator.adaptive()),
          );
        }
        if (model.error != null) {
          return SliverToBoxAdapter(
            child: Notice(humanError(model.error!), retry: refresh),
          );
        }
        final upright = front;
        VoidCallback? askTerm() => session.reader.canAsk
            ? () => widget.ask(book, w.librarySearchAskQuestion(model.query))
            : null;
        if (model.result case final SearchResults hits when upright) {
          return SliverToBoxAdapter(
            child: SearchFound(
              session,
              openFound,
              hits,
              model.query,
              key: ValueKey(model.query),
              group: openGroup,
              suggest: (v) => changed(v, now: true),
              note: visit,
              person: (item) => visit(item, person: true),
              ask: askTerm(),
            ),
          );
        }
        if (model.result case final SearchResults hits) {
          return padded(
            ResultList(
              session,
              widget.open,
              hits,
              model.query,
              key: ValueKey(model.query),
              suggest: (v) => changed(v, now: true),
              note: visit,
              person: (item) => visit(item, person: true),
              ask: askTerm(),
            ),
          );
        }
        Widget suggestions() => FutureBuilder(
          future: session.home,
          builder: (context, state) {
            final groups = state.data?.groups;
            return Column(
              children: [
                for (final section in ['recent', 'also'])
                  if (groups?[section] case final rows?)
                    for (final row in rows)
                      BookShelf(
                        session,
                        row,
                        widget.open,
                        flush: true,
                        searchInset: profile == null ? null : inset,
                        seeAll: profile != null && section == 'recent'
                            ? widget.close
                            : null,
                      ),
              ],
            );
          },
        );
        if (d.couch) {
          return SliverToBoxAdapter(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(w.tvSearchTitle, 34, bold: true, phone: PhoneText.page),
                gap(16),
                text(
                  w.tvSearchBody,
                  26,
                  color: muted,
                  phone: PhoneText.heading,
                ),
                gap(28),
                suggestions(),
              ],
            ),
          );
        }
        final past = model.recent?.items ?? [];
        if (upright) {
          return SliverToBoxAdapter(
            child: SearchStart(
              session,
              widget.open,
              finds: finds,
              visit: again,
            ),
          );
        }
        return SliverMainAxisGroup(
          slivers: [
            if (past.isEmpty) SliverToBoxAdapter(child: suggestions()),
            padded(
              SliverList.list(
                children: [
                  if (past.isNotEmpty) ...[
                    Row(
                      children: [
                        Expanded(
                          child: Semantics(
                            header: true,
                            container: true,
                            child: text(
                              w.librarySearchRecent,
                              15,
                              color: muted,
                              bold: true,
                            ),
                          ),
                        ),
                        Semantics(
                          container: true,
                          child: action(
                            w.librarySearchClear,
                            null,
                            model.clear,
                          ),
                        ),
                      ],
                    ),
                    for (final term in past)
                      Press(
                        term,
                        () => changed(term, now: true),
                        SizedBox(
                          height: 48,
                          child: Row(
                            spacing: 12,
                            children: [
                              const WpGlyph(
                                Icons.history,
                                size: 18,
                                color: muted,
                              ),
                              Expanded(
                                child: text(
                                  term,
                                  16,
                                  lines: 1,
                                  phone: PhoneText.body,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                  ] else if (book != null) ...[
                    text(
                      w.librarySearchCurrentBook,
                      15,
                      color: muted,
                      bold: true,
                    ),
                    gap(12),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: action(
                        book.title,
                        Icons.menu_book_outlined,
                        () => widget.open(book),
                      ),
                    ),
                    if (session.reader.canAsk) ...[
                      gap(10),
                      Align(
                        alignment: Alignment.centerLeft,
                        child: action(
                          w.librarySearchAskBook,
                          Icons.auto_awesome_outlined,
                          () => widget.ask(book, null),
                        ),
                      ),
                    ],
                  ] else ...[
                    gap(24),
                    const WpGlyph(Icons.search, size: 32),
                    gap(12),
                    text(
                      w.librarySearchYourLibrary,
                      22,
                      align: TextAlign.center,
                      bold: true,
                      phone: PhoneText.lead,
                    ),
                    gap(8),
                    text(
                      w.librarySearchHint,
                      16,
                      color: muted,
                      align: TextAlign.center,
                      phone: PhoneText.second,
                    ),
                    gap(16),
                    Center(
                      child: action(
                        w.libraryBrowseLibrary,
                        Icons.local_library_outlined,
                        widget.close,
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ],
        );
      },
    );
    if (d.couch) {
      return Padding(
        padding: EdgeInsets.fromLTRB(d.w * .047, d.h * .06, d.w * .047, 12),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              width: d.w * .302,
              child: TvKeyboard(input, titles, changed),
            ),
            gap(d.w * .031),
            Expanded(child: CustomScrollView(slivers: [results])),
          ],
        ),
      );
    }
    if (front) {
      return ArrowReach(
        PhoneSearchView(
          controller: input,
          account: profile,
          back: widget.back,
          edit: changed,
          submit: (value) => changed(value, now: true),
          inset: inset,
          results: results,
        ),
      );
    }
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: inset),
      child: CustomScrollView(
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
        slivers: [
          SliverToBoxAdapter(
            child: Padding(
              padding: EdgeInsets.only(
                top: d.wideBrowser
                    ? 6
                    : d.mobile
                    ? 12
                    : 18,
                bottom: d.panelLayout ? 24 : 14,
              ),
              child: Row(
                spacing: 8,
                children: [
                  circle(
                    w.commonBack,
                    Icons.arrow_back_ios_new,
                    widget.back,
                    flat: true,
                  ),
                  Expanded(
                    child: TweenAnimationBuilder<double>(
                      duration: motion(context, 235),
                      curve: curve,
                      tween: Tween(begin: d.mobile ? 1.0 : .32, end: 1),
                      builder: (context, fraction, child) => Align(
                        alignment: Alignment.centerLeft,
                        child: FractionallySizedBox(
                          widthFactor: fraction,
                          child: child,
                        ),
                      ),
                      child: TextField(
                        autofocus: !d.mobile && widget.initial.isEmpty,
                        controller: input,
                        autocorrect: false,
                        style: type(
                          d.panelLayout ? 20 : onPhone(context, 17, 16),
                          color: Tones.of(context).ink,
                        ),
                        inputFormatters: [
                          LengthLimitingTextInputFormatter(100),
                        ],
                        textInputAction: TextInputAction.search,
                        onChanged: changed,
                        onSubmitted: (v) => changed(v, now: true),
                        decoration: InputDecoration(
                          hintText: w.librarySearchPlaceholder,
                          filled: true,
                          isDense: true,
                          fillColor: Tones.of(
                            context,
                          ).ink.withValues(alpha: d.panelLayout ? .115 : .06),
                          prefixIcon: const WpGlyph(Icons.search, size: 20),
                          prefixIconConstraints: const BoxConstraints(
                            minHeight: 44,
                            minWidth: 44,
                          ),
                          contentPadding: EdgeInsets.symmetric(
                            vertical: d.panelLayout ? 16 : 10,
                            horizontal: 16,
                          ),
                          border: const OutlineInputBorder(
                            borderSide: BorderSide.none,
                            borderRadius: BorderRadius.all(Radius.circular(32)),
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
          results,
          const SliverToBoxAdapter(child: SizedBox(height: 148)),
        ],
      ),
    );
  }
}
