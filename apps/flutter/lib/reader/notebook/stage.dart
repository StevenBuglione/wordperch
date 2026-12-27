import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/note_facts.dart';
import '../../domain/notebook/block.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/notebook/note_page.dart';
import '../../ui/pane_stack.dart';
import '../navigation.dart';
import '../phone_chrome.dart';
import '../wide/beside.dart';
import '../wide/notebook.dart';
import 'doors.dart';
import 'home.dart';
import 'journal.dart';
import 'light.dart';
import 'page/view.dart';
import 'search.dart';
import 'shelf.dart';

class NotebookStage extends StatefulWidget {
  const NotebookStage(
    this.doors, {
    required this.active,
    required this.older,
    required this.showOlder,
    required this.openNote,
    required this.notes,
    super.key,
  });
  final NotesDoors doors;
  final bool active, older;
  final ValueChanged<bool> showOlder;
  final ValueChanged<String> openNote;
  final Widget notes;

  @override
  State<NotebookStage> createState() => NotebookStageState();
}

class NotebookStageState extends State<NotebookStage> {
  late final shelf = NotesShelf(widget.doors.session);
  late final search = NotesSearch(shelf);
  final _beside = GlobalKey<NavigatorState>();
  late final _moved = PagesMoved(_turned);
  BookNotes? book;

  bool get _deep => _beside.currentState?.canPop() ?? false;

  String? _shown;

  void _turned() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted) return;
    setState(() {
      if (!_deep) _shown = null;
    });
  });

  BuildContext get _door => _beside.currentContext ?? context;

  @override
  void initState() {
    super.initState();
    shelf.show(now: widget.active);
  }

  @override
  void didUpdateWidget(NotebookStage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.active != widget.active) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) shelf.show(now: widget.active);
      });
    }
  }

  @override
  void dispose() {
    search.dispose();
    shelf.dispose();
    super.dispose();
  }

  bool back({bool onlyPages = false}) {
    if (_deep) {
      unawaited(_beside.currentState!.maybePop());
      return true;
    }
    if (onlyPages) return false;
    if (widget.older) {
      widget.showOlder(false);
      return true;
    }
    if (book != null) {
      setState(() => book = null);
      return true;
    }
    if (search.open) {
      search.stop();
      return true;
    }
    return false;
  }

  bool front() {
    final deep = _deep || book != null || search.open;
    _beside.currentState?.popUntil((page) => page.isFirst);
    if (search.open) search.stop();
    if (book != null) setState(() => book = null);
    return deep;
  }

  void write([String? about]) =>
      unawaited(openNotePage(_door, widget.doors, book: about ?? book?.book));

  void _page(String id) {
    search.focus.unfocus();
    unawaited(openNotePage(_door, widget.doors, id: id));
  }

  void _made(List<PageBlock> blocks) => unawaited(
    openNotePage(_door, widget.doors, book: book?.book, steps: writing(blocks)),
  );

  void _note(String id) {
    search.focus.unfocus();
    widget.openNote(id);
  }

  void _found(NoteFacts fact) => _note(fact.id);

  Future<void> _leave() async {
    search.stop();
    final pages = _beside.currentState;
    while (pages != null && pages.canPop()) {
      final before = _moved.deep;
      await pages.maybePop();
      if (!mounted || before == _moved.deep) break;
    }
    if (mounted && widget.older) widget.showOlder(false);
  }

  Future<void> _choose(BookNotes next) async {
    await _leave();
    if (mounted) setState(() => book = next);
  }

  Future<void> _recent(PageCard card) async {
    if (_shown == card.id && _deep) return;
    await _leave();
    if (!mounted) return;
    setState(() {
      _shown = card.id;
      book =
          shelf.books.where((one) => one.book == card.book).firstOrNull ?? book;
    });
    _page(card.id);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([
      shelf,
      search,
      widget.doors.session.readingSpot,
    ]),
    builder: (context, _) {
      final fits = ListBeside.fits(context);
      final books = shelf.books;
      if (!fits && !_deep ||
          books.isEmpty ||
          !shelf.settled ||
          shelf.home == null) {
        return _single(context);
      }
      final about =
          books.where((one) => one.book == book?.book).firstOrNull ??
          books.first;
      final pane = NotesPane(_beside, page: _besideList(about), moved: _moved);
      if (!fits) return pane;
      return WideNotebook(
        widget.doors,
        shelf,
        search,
        books: books,
        chosen: about,
        older: widget.older,
        choose: (next) => unawaited(_choose(next)),
        showOlder: () {
          search.stop();
          _beside.currentState?.popUntil((page) => page.isFirst);
          widget.showOlder(true);
        },
        shown: _shown,
        page: (card) => unawaited(_recent(card)),
        write: () => write(about.book),
        pane: pane,
      );
    },
  );

  Widget _besideList(BookNotes about) {
    if (search.words.isNotEmpty) {
      return FoundBeside(search, page: (card) => _page(card.id), note: _found);
    }
    if (widget.older) return widget.notes;
    return JournalPage(
      widget.doors,
      shelf,
      about,
      key: ValueKey('beside:${about.book}'),
      told: _told(about),
      back: back,
      page: _page,
      write: () => write(about.book),
      note: _note,
      made: _made,
    );
  }

  Widget? _told(BookNotes about) {
    final worth = shelf.home?.worth;
    if (worth == null) return null;
    final of = shelf.home!.recent
        .where((page) => page.id == worth.page)
        .firstOrNull
        ?.book;
    if (of != null && of != about.book) return null;
    return WorthTelling(worth.text, () => _page(worth.page));
  }

  Widget _single(BuildContext context) {
    final about = book;
    return PaneStack(
      [
        Pane(
          const ValueKey('notes'),
          NotesHome(
            widget.doors,
            shelf,
            search,
            journal: (next) {
              search.focus.unfocus();
              setState(() => book = next);
            },
            page: (PageCard card) => _page(card.id),
            write: write,
            older: () => widget.showOlder(true),
            note: _found,
          ),
        ),
        if (about != null)
          Pane(
            ValueKey('journal:${about.book}'),
            JournalPage(
              widget.doors,
              shelf,
              about,
              back: back,
              page: _page,
              write: write,
              note: _note,
              made: _made,
            ),
          ),
        if (widget.older)
          Pane(
            const ValueKey('older'),
            Stack(
              fit: StackFit.expand,
              clipBehavior: Clip.none,
              children: [
                NotesLight(widget.doors.session, about?.book, strength: .2),
                widget.notes,
              ],
            ),
          ),
      ],
      leave: back,
      backs: () =>
          widget.active &&
          about != null &&
          !widget.older &&
          ReaderNavigation.of(context)?.covering != true,
      bleed: PhoneChrome.backgroundOf(context),
    );
  }
}
