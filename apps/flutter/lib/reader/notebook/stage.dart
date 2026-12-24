import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/note_facts.dart';
import '../../domain/notebook/block.dart';
import '../../domain/notebook/journal.dart';
import '../../domain/notebook/note_page.dart';
import '../../ui/pane_stack.dart';
import '../phone_chrome.dart';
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
  BookNotes? book;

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

  bool back() {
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
    final deep = book != null || search.open;
    if (search.open) search.stop();
    if (book != null) setState(() => book = null);
    return deep;
  }

  void write([String? about]) =>
      unawaited(openNotePage(context, widget.doors, book: about ?? book?.book));

  void _page(String id) {
    search.focus.unfocus();
    unawaited(openNotePage(context, widget.doors, id: id));
  }

  void _made(List<PageBlock> blocks) => unawaited(
    openNotePage(
      context,
      widget.doors,
      book: book?.book,
      steps: writing(blocks),
    ),
  );

  void _note(String id) {
    search.focus.unfocus();
    widget.openNote(id);
  }

  void _found(NoteFacts fact) => _note(fact.id);

  @override
  Widget build(BuildContext context) {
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
                NotesLight(widget.doors.session, about?.book, strength: .3),
                widget.notes,
              ],
            ),
          ),
      ],
      leave: back,
      bleed: PhoneChrome.backgroundOf(context),
    );
  }
}
