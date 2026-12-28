import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/note_facts.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/notebook/note_page.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../note_review.dart';
import '../notebook/doors.dart';
import '../notebook/kept_lines.dart';
import '../notebook/light.dart';
import '../notebook/page_cover.dart';
import '../notebook/search.dart';
import '../notebook/shelf.dart';
import '../notebook/titles.dart';
import '../notebook/way_page.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import 'arrows.dart';
import 'beside.dart';
import 'column.dart';
import 'find_field.dart';

class WideNotebook extends StatelessWidget {
  const WideNotebook(
    this.doors,
    this.shelf,
    this.search, {
    required this.books,
    required this.chosen,
    required this.older,
    required this.choose,
    required this.showOlder,
    required this.page,
    required this.write,
    required this.pane,
    this.shown,
    super.key,
  });
  final String? shown;
  final NotesDoors doors;
  final NotesShelf shelf;
  final NotesSearch search;
  final List<BookNotes> books;
  final BookNotes chosen;
  final bool older;
  final ValueChanged<BookNotes> choose;
  final VoidCallback showOlder, write;
  final ValueChanged<PageCard> page;
  final Widget pane;

  static const _recent = 8;

  String _kept(BuildContext context, BookNotes book) {
    final w = context.words;
    final said = [
      if (book.notes > 0)
        book.notes == 1 ? w.pagesNoteOne : w.pagesNoteMany(book.notes),
      if (book.pages > 0)
        book.pages == 1 ? w.pagesOne : w.pagesMany(book.pages),
    ];
    return said.isEmpty ? w.wideNoNotesYet : said.join(', ');
  }

  @override
  Widget build(BuildContext context) => ListBeside(
    behind: NotesLight(doors.session, chosen.book, strength: .66),
    list: Builder(builder: _list),
    page: pane,
  );

  Widget _list(BuildContext context) {
    final w = context.words;
    final home = shelf.home!;
    return ReachTop(
      heading: ListName(w.appTabNotes),
      held: Padding(
        padding: const EdgeInsets.fromLTRB(UiEdge.page, 4, UiEdge.page, 6),
        child: Row(
          spacing: 8,
          children: [
            Expanded(
              child: FindField(
                w.pagesSearchShort,
                field: search.field,
                focus: search.focus,
                changed: (words) {
                  if (words.isNotEmpty && !search.open) search.start();
                },
              ),
            ),
            GlassSurface(
              child: circle(w.pagesNew, Icons.edit_square, write, flat: true),
            ),
          ],
        ),
      ),
      (context, status) => ListView(
        key: const PageStorageKey('wide notebook'),
        clipBehavior: Clip.none,
        padding: EdgeInsets.only(
          top: status + 4,
          bottom: PhoneChrome.clearanceOf(context) + 24,
        ),
        children: [
          if (shelf.unread) _said(context, w.pagesUnread),
          if (home.rest case final rest?)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
              child: NotesResting(rest),
            ),
          _all(context),
          for (final book in books)
            ListLine(
              book.title,
              detail: _kept(context, book),
              detailLines: 2,
              leading: PageCover(shelf.session, book.book, book.title, 34),
              chosen:
                  !older &&
                  shown == null &&
                  search.words.isEmpty &&
                  book.book == chosen.book,
              run: () => choose(book),
            ),
          if (home.recent.isNotEmpty) ...[
            ListTop(w.pagesRecent),
            for (final card in home.recent.take(_recent))
              ListLine(
                pageTitle(w, card),
                detail: [
                  if (card.kind == PageKind.book) w.pagesWhole,
                  sayDay(context, card.changed),
                ].join(' · '),
                leading: _sign(context, pageIcon(card.kind)),
                chosen: card.id == shown,
                run: () => page(card),
              ),
          ],
          const SizedBox(height: 18),
          ..._rest(context),
        ],
      ),
    );
  }

  Widget _all(BuildContext context) => ListLine(
    context.words.pagesAll,
    detail: context.words.pagesAllDetail,
    detailLines: 2,
    leading: _sign(context, Icons.highlight_outlined),
    chosen: older,
    run: showOlder,
  );

  List<Widget> _rest(BuildContext context) {
    final w = context.words;
    final due = shelf.due.length;
    return [
      if (due > 0)
        ListLine(
          w.pagesWorth,
          detail: due == 1 ? w.pagesWorthOne : w.pagesWorthMany(due),
          detailLines: 2,
          leading: _sign(context, Icons.history),
          run: () => unawaited(
            showPage<void>(
              context,
              CardRound(shelf.session.notebook, shelf.due),
            ),
          ),
        ),
      if (shelf.desk.lastWay != null)
        ListLine(
          w.notebookLookWay,
          detail: w.pagesWayDetail,
          detailLines: 2,
          leading: _sign(context, Icons.tune),
          run: () => unawaited(
            showPage<void>(
              context,
              CollectionDock.beside(
                context,
                WayPage(doors, book: (id: chosen.book, title: chosen.title)),
              ),
              allowSnapshotting: false,
            ),
          ),
        ),
    ];
  }

  Widget _said(BuildContext context, String words) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 4, UiEdge.page, 12),
    child: text(words, PhoneText.second.size, color: quiet(context)),
  );

  Widget _sign(BuildContext context, IconData icon) => SizedBox(
    width: 34,
    child: Center(child: WpGlyph(icon, size: 21, color: Tones.of(context).ink)),
  );
}

class WorthTelling extends StatelessWidget {
  const WorthTelling(this.words, this.open, {super.key});
  final String words;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 28),
    child: FrontPanel(
      words,
      open,
      child: text(words, PhoneText.lead.size, height: 1.35, tracking: -.3),
    ),
  );
}

class NotesPane extends StatelessWidget {
  const NotesPane(
    this.pages, {
    required this.page,
    required this.moved,
    super.key,
  });
  final GlobalKey<NavigatorState> pages;
  final Widget page;
  final NavigatorObserver moved;

  @override
  Widget build(BuildContext context) => Theme(
    data: Theme.of(context).copyWith(
      pageTransitionsTheme: const PageTransitionsTheme(
        builders: {
          TargetPlatform.android: _AtOnce(),
          TargetPlatform.iOS: _AtOnce(),
          TargetPlatform.linux: _AtOnce(),
          TargetPlatform.macOS: _AtOnce(),
          TargetPlatform.windows: _AtOnce(),
          TargetPlatform.fuchsia: _AtOnce(),
        },
      ),
    ),
    child: LayoutBuilder(
      builder: (context, box) {
        final height = box.maxHeight + PhoneChrome.statusOf(context);
        return OverflowBox(
          alignment: Alignment.bottomCenter,
          minHeight: height,
          maxHeight: height,
          child: MediaQuery(
            data: MediaQuery.of(context).copyWith(
              padding: EdgeInsets.only(
                top: PhoneChrome.statusOf(context),
                bottom: PhoneChrome.clearanceOf(context),
              ),
            ),
            child: _Uncovered(
              (open) => Navigator(
                requestFocus: open,
                key: pages,
                clipBehavior: Clip.none,
                observers: [moved],
                pages: [
                  MaterialPage(
                    key: const ValueKey('notes beside'),
                    allowSnapshotting: false,
                    child: Padding(
                      padding: EdgeInsets.only(
                        top: PhoneChrome.statusOf(context),
                      ),
                      child: page,
                    ),
                  ),
                ],
                onDidRemovePage: (_) {},
              ),
            ),
          ),
        );
      },
    ),
  );
}

class _Uncovered extends StatefulWidget {
  const _Uncovered(this.pages);
  final Widget Function(bool open) pages;

  @override
  State<_Uncovered> createState() => _UncoveredState();
}

class _UncoveredState extends State<_Uncovered> {
  bool _covered = true;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (ModalRoute.isCurrentOf(context) ?? true) _covered = false;
  }

  @override
  Widget build(BuildContext context) =>
      ExcludeFocus(excluding: _covered, child: widget.pages(!_covered));
}

class PagesMoved extends NavigatorObserver {
  PagesMoved(this._moved);
  final VoidCallback _moved;
  int deep = 0;

  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) => deep++;

  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) => _left();

  @override
  void didRemove(Route<dynamic> route, Route<dynamic>? previousRoute) =>
      _left();

  void _left() {
    deep--;
    _moved();
  }
}

class _AtOnce extends PageTransitionsBuilder {
  const _AtOnce();

  @override
  Duration get transitionDuration => Duration.zero;
  @override
  Duration get reverseTransitionDuration => Duration.zero;

  @override
  Widget buildTransitions<T>(
    PageRoute<T> route,
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) => child;
}

class FoundBeside extends StatelessWidget {
  const FoundBeside(
    this.search, {
    required this.page,
    required this.note,
    super.key,
  });
  final NotesSearch search;
  final ValueChanged<PageCard> page;
  final ValueChanged<NoteFacts> note;

  @override
  Widget build(BuildContext context) => ReachTop(
    (context, status) => ArrowReach(
      CustomScrollView(
        clipBehavior: Clip.none,
        slivers: [
          SliverToBoxAdapter(child: SizedBox(height: status)),
          ...WideColumn.slivers(
            context,
            foundNotes(context, search, page: page, note: note),
          ),
          SliverToBoxAdapter(
            child: SizedBox(height: PhoneChrome.clearanceOf(context) + 34),
          ),
        ],
      ),
    ),
  );
}
