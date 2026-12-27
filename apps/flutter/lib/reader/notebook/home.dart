import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/note_facts.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/notebook/note_page.dart';
import '../../kit.dart';
import '../../ui/riding_title.dart';
import '../../ui/title_search.dart';
import '../chapter_name.dart' show chapterSpoken;
import '../components.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../note_review.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../settings/heading.dart';
import '../settings/phone_ai.dart';
import '../wide/column.dart';
import '../wide/notes.dart';
import 'covers.dart';
import 'doors.dart';
import 'kept_lines.dart';
import 'light.dart';
import 'rows.dart';
import 'search.dart';
import 'shelf.dart';
import 'titles.dart';
import 'way_page.dart';

class NotesHome extends StatefulWidget {
  const NotesHome(
    this.doors,
    this.shelf,
    this.search, {
    required this.journal,
    required this.page,
    required this.write,
    required this.older,
    required this.note,
    super.key,
  });
  final NotesDoors doors;
  final NotesShelf shelf;
  final NotesSearch search;
  final ValueChanged<BookNotes> journal;
  final ValueChanged<PageCard> page;
  final void Function(String? book) write;
  final VoidCallback older;
  final ValueChanged<NoteFacts> note;

  @override
  State<NotesHome> createState() => _NotesHomeState();
}

class _NotesHomeState extends State<NotesHome> {
  final scroll = ScrollController();
  String? chosen;

  NotesShelf get shelf => widget.shelf;
  LibrarySession get session => shelf.session;

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  List<BookNotes> get books {
    final kept = shelf.home?.books ?? const <BookNotes>[];
    final reading = session.readingSpot.value?.book;
    if (reading == null) return kept;
    final own = kept.where((book) => book.book == reading.id).firstOrNull;
    return [
      own ??
          (
            book: reading.id,
            title: reading.title,
            pages: 0,
            notes: 0,
            changed: 0,
          ),
      for (final book in kept)
        if (book.book != reading.id) book,
    ];
  }

  String? _bookOf(Insight worth) => shelf.home?.recent
      .where((page) => page.id == worth.page)
      .firstOrNull
      ?.book;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([shelf, widget.search, session.readingSpot]),
    builder: (context, _) {
      final home = shelf.home;
      final books = this.books;
      final at = books.indexWhere((book) => book.book == chosen);
      final book = books.elementAtOrNull(at < 0 ? 0 : at);
      final empty =
          home != null && home.empty && shelf.cards.catalog.byId.isEmpty;
      final searching = widget.search.open && widget.search.words.isNotEmpty;
      final w = context.words;
      return RidingTitles(
        child: Stack(
          fit: StackFit.expand,
          clipBehavior: Clip.none,
          children: [
            NotesLight(
              session,
              book?.book,
              strength: widget.search.open ? .2 : 1,
            ),
            ReachTop(
              (context, status) => RefreshIndicator.adaptive(
                edgeOffset: 60 + status,
                onRefresh: shelf.refresh,
                child: CustomScrollView(
                  controller: scroll,
                  clipBehavior: Clip.none,
                  keyboardDismissBehavior:
                      ScrollViewKeyboardDismissBehavior.onDrag,
                  physics: const AlwaysScrollableScrollPhysics(
                    parent: BouncingScrollPhysics(),
                  ),
                  slivers: [
                    SliverToBoxAdapter(
                      child: SizedBox(
                        height: (displayOf(context).short ? 58 : 74) + status,
                      ),
                    ),
                    if (searching)
                      ...WideColumn.slivers(
                        context,
                        foundNotes(
                          context,
                          widget.search,
                          page: widget.page,
                          note: widget.note,
                        ),
                      )
                    else if (home == null || !shelf.settled)
                      _waiting(context)
                    else if (empty && book == null)
                      _empty(context)
                    else
                      ..._shelves(context, home, books, book, empty: empty),
                    SliverToBoxAdapter(
                      child: SizedBox(
                        height: PhoneChrome.clearanceOf(context) + 34,
                      ),
                    ),
                  ],
                ),
              ),
            ),
            Positioned(
              top: 6,
              left: WideColumn.side(context),
              right: WideColumn.side(context),
              child: TitleSearch(
                title: PhoneTitle(
                  w.appTabNotes,
                  landscape: displayOf(context).short,
                ),
                name: w.appTabNotes,
                freshLabel: w.pagesNew,
                fresh: () => widget.write(null),
                label: w.pagesSearch,
                hint: w.pagesSearchShort,
                close: w.commonClose,
                open: widget.search.open,
                field: widget.search.field,
                focus: widget.search.focus,
                start: widget.search.start,
                stop: widget.search.stop,
                enabled: !empty || widget.search.open,
              ),
            ),
          ],
        ),
      );
    },
  );

  List<Widget> _shelves(
    BuildContext context,
    NotebookHome home,
    List<BookNotes> books,
    BookNotes? book, {
    required bool empty,
  }) {
    final w = context.words;
    final due = shelf.due.length;
    final beside = displayOf(context).short && !giantText(context);
    return [
      if (shelf.unread)
        SliverToBoxAdapter(
          child: Padding(
            padding: EdgeInsets.fromLTRB(_edge(context), 0, _edge(context), 18),
            child: text(
              w.pagesUnread,
              15,
              color: Tones.of(context).coverCaption,
            ),
          ),
        ),
      if (book != null) ...[
        if (beside)
          SliverPadding(
            padding: const EdgeInsets.only(bottom: 30),
            sliver: SliverToBoxAdapter(
              child: CoversBeside(
                _covers(books, book, CoversBeside.across),
                child: _said(context, home, book, empty: empty, beside: true),
              ),
            ),
          )
        else ...[
          SliverToBoxAdapter(child: _covers(books, book, JournalCovers.large)),
          SliverToBoxAdapter(child: _said(context, home, book, empty: empty)),
        ],
      ],
      if (displayOf(context).roomy)
        ...WideColumn.slivers(context, [
          SliverToBoxAdapter(
            child: LatestNotes(
              shelf.cards.catalog.entries,
              book: book?.book,
              open: widget.note,
            ),
          ),
        ]),
      ...WideColumn.slivers(context, [
        SliverPadding(
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          sliver: SliverList.list(
            children: [
              if (home.rest case final rest?)
                SizedBox(width: double.infinity, child: NotesResting(rest)),
              if (book == null)
                Padding(
                  padding: const EdgeInsets.only(bottom: 26),
                  child: NotesPills(
                    write: () => widget.write(null),
                    writeLabel: w.pagesWrite,
                  ),
                ),
              AnimatedSize(
                duration: motion(context, 260),
                curve: curve,
                alignment: Alignment.topCenter,
                child: due == 0
                    ? const SizedBox(width: double.infinity)
                    : NotesRow(
                        name: w.pagesWorth,
                        detail: due == 1
                            ? w.pagesWorthOne
                            : w.pagesWorthMany(due),
                        icon: Icons.history,
                        run: () => unawaited(
                          showPage<void>(
                            context,
                            CardRound(session.notebook, shelf.due),
                          ),
                        ),
                      ),
              ),
              if (!empty)
                NotesRow(
                  name: w.pagesAll,
                  detail: w.pagesAllDetail,
                  icon: Icons.highlight_outlined,
                  run: widget.older,
                ),
              if (shelf.desk.lastWay != null)
                NotesRow(
                  name: w.notebookLookWay,
                  detail: w.pagesWayDetail,
                  icon: Icons.tune,
                  run: () => unawaited(
                    showPage<void>(
                      context,
                      WayPage(
                        widget.doors,
                        book: book == null
                            ? null
                            : (id: book.book, title: book.title),
                      ),
                      allowSnapshotting: false,
                    ),
                  ),
                ),
            ],
          ),
        ),
        if (home.recent.isNotEmpty) ...[
          SliverToBoxAdapter(child: NotesHeading(w.pagesRecent)),
          SliverPadding(
            padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
            sliver: SliverList.builder(
              itemCount: home.recent.length,
              itemBuilder: (context, i) {
                final page = home.recent[i];
                final from = home.books
                    .where((book) => book.book == page.book)
                    .firstOrNull
                    ?.title;
                return NotesRow(
                  name: pageTitle(w, page),
                  detail: page.kind == PageKind.book
                      ? w.pagesWhole
                      : [
                          ?from,
                          ?chapterSpoken(w, page.chapter, page.chapterTitle),
                          if (from == null && page.title.trim().isNotEmpty)
                            page.preview,
                        ].join(', '),
                  icon: pageIcon(page.kind),
                  trailing: sayDay(context, page.changed),
                  run: () => widget.page(page),
                );
              },
            ),
          ),
        ],
      ]),
    ];
  }

  JournalCovers _covers(List<BookNotes> books, BookNotes book, double wide) =>
      JournalCovers(
        session,
        books,
        chosen: books.indexOf(book),
        choose: (i) => setState(() => chosen = books[i].book),
        open: widget.journal,
        wide: wide,
      );

  static double _edge(BuildContext context) =>
      WideColumn.side(context, most: WideColumn.reading);

  static double _middle(BuildContext context, double own) =>
      displayOf(context).roomy ? WideColumn.side(context, most: _worth) : own;

  static const _worth = 520.0;

  Widget _said(
    BuildContext context,
    NotebookHome home,
    BookNotes book, {
    required bool empty,
    bool beside = false,
  }) {
    final w = context.words;
    final align = beside ? TextAlign.start : TextAlign.center;
    final tone = Tones.of(context);
    final worth = home.worth;
    final about = worth == null ? null : _bookOf(worth);
    final telling = worth != null && (about == null || about == book.book);
    final ask = widget.doors.ask;
    final counted = [
      if (book.pages > 0)
        book.pages == 1 ? w.pagesOne : w.pagesMany(book.pages),
      if (book.notes > 0)
        book.notes == 1 ? w.pagesNoteOne : w.pagesNoteMany(book.notes),
    ].join(', ');
    final line = telling ? worth.text : book.title;
    return Padding(
      padding: beside
          ? const EdgeInsets.only(right: UiEdge.page)
          : EdgeInsets.fromLTRB(
              _middle(context, UiEdge.page),
              26,
              _middle(context, UiEdge.page),
              34,
            ),
      child: Column(
        children: [
          AnimatedSwitcher(
            duration: motion(context, 220),
            child: Press(
              key: ValueKey((book.book, line)),
              line,
              () => telling
                  ? widget.page(PageCard({'id': worth.page}))
                  : widget.journal(book),
              SizedBox(
                width: double.infinity,
                child: Column(
                  spacing: beside ? 6 : 10,
                  crossAxisAlignment: beside
                      ? CrossAxisAlignment.start
                      : CrossAxisAlignment.center,
                  children: [
                    Text(
                      line,
                      textAlign: align,
                      style: type(
                        28,
                        book: !displayOf(context).mobile,
                        weight: displayOf(context).mobile
                            ? FontWeight.w700
                            : null,
                        height: 1.12,
                        tracking: -.6,
                        color: tone.ink,
                        optical: true,
                      ),
                    ),
                    text(
                      telling
                          ? book.title
                          : counted.isEmpty
                          ? (empty ? w.pagesEmptyBody : w.pagesJournalEmpty)
                          : counted,
                      15,
                      height: 1.38,
                      align: align,
                      color: tone.coverCaption,
                    ),
                  ],
                ),
              ),
              grow: false,
              radius: UiCorner.cell,
            ),
          ),
          if (telling && worth.first)
            Padding(
              padding: const EdgeInsets.only(top: 10),
              child: WrittenForYou(
                align: align,
                () => unawaited(
                  openPreference<void>(context, PhoneAiPage(session)),
                ),
              ),
            ),
          SizedBox(height: beside ? 18 : 22),
          NotesPills(
            write: () => widget.write(book.book),
            writeLabel: w.pagesWrite,
            talkLabel: w.pagesTalk,
            talk: ask == null
                ? null
                : () => unawaited(
                    talkAbout(widget.doors, book.book, () {
                      return telling
                          ? w.pagesTalkAbout(worth.text)
                          : w.pagesTalkAbout(book.title);
                    }),
                  ),
          ),
        ],
      ),
    );
  }

  Widget _waiting(BuildContext context) {
    final w = context.words;
    return SliverFillRemaining(
      hasScrollBody: false,
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          _middle(context, 44),
          0,
          _middle(context, 44),
          120,
        ),
        child: Center(
          child: !shelf.unread
              ? const CircularProgressIndicator.adaptive()
              : Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    text(
                      w.pagesUnread,
                      17,
                      height: 1.4,
                      align: TextAlign.center,
                      color: Tones.of(context).coverCaption,
                    ),
                    gap(8),
                    TextButton(
                      onPressed: () => unawaited(shelf.refresh()),
                      child: text(
                        w.commonTryAgain,
                        17,
                        weight: FontWeight.w600,
                        color: Tones.of(context).accent,
                      ),
                    ),
                  ],
                ),
        ),
      ),
    );
  }

  Widget _empty(BuildContext context) {
    final w = context.words;
    return SliverFillRemaining(
      hasScrollBody: false,
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          _middle(context, 30),
          0,
          _middle(context, 30),
          60,
        ),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Text(
              w.pagesEmptyTitle,
              textAlign: TextAlign.center,
              style: type(
                34,
                book: !displayOf(context).mobile,
                weight: displayOf(context).mobile ? FontWeight.w700 : null,
                height: 1.1,
                tracking: -.7,
                color: Tones.of(context).ink,
                optical: true,
              ),
            ),
            gap(14),
            text(
              w.pagesEmptyBody,
              17,
              height: 1.42,
              align: TextAlign.center,
              color: Tones.of(context).coverCaption,
            ),
            gap(28),
            NotesPills(
              talk: widget.doors.library,
              talkLabel: w.pagesEmptyRead,
              write: () => widget.write(null),
              writeLabel: w.pagesWrite,
            ),
          ],
        ),
      ),
    );
  }
}

Future<void> talkAbout(
  NotesDoors doors,
  String id,
  String Function() question,
) async {
  final book = await doors.book(id);
  if (book != null) doors.ask?.call(book, question());
}
