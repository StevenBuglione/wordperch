import 'i18n/language.dart';
import '../domain/study_shortcuts.dart';
import 'study/note_tabs.dart';
import 'export_page.dart';
import 'note_browser.dart';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../kit.dart';
import 'annotation_editor.dart';
import 'components.dart';
import 'library_session.dart';
import 'note_handoff.dart';
import 'note_list.dart';
import 'note_review.dart';
import 'note_suggestions.dart';
import 'notebook_index.dart';

class NotebookPage extends StatefulWidget {
  const NotebookPage(this.session, {super.key});
  final LibrarySession session;
  @override
  State<NotebookPage> createState() => NotebookPageState();
}

class NotebookPageState extends State<NotebookPage> {
  late final index = NotebookIndex(widget.session.notebook);
  final search = TextEditingController();
  Json? selected;
  bool opening = false, collapsed = false;
  bool get display => widget.session.api.isDisplay;
  @override
  void initState() {
    super.initState();
    widget.session.addListener(refresh);
    index.reset();
  }

  @override
  void dispose() {
    widget.session.removeListener(refresh);
    index.dispose();
    search.dispose();
    super.dispose();
  }

  void refresh() {
    selected = null;
    index.reset();
  }

  Future<void> shortcut({required bool due, SavedTarget? saved}) async {
    search.clear();
    index.query('');
    index.narrow(NoteFilter.all, null);
    index.reset();
    await index.load(all: true);
    if (!mounted || !TickerMode.valuesOf(context).enabled) return;
    if (index.error != null || index.more) {
      toast(context, context.words.clientCouldnTLoadYourNotesTryAgain);
      return;
    }
    if (due) return tool('review');
    final found = index.visible.where((n) => n['id'] == saved?.id).singleOrNull;
    if (saved == null || found == null || savedTarget(found) != saved) {
      setState(() => selected = null);
      toast(context, context.words.notesSavedNoteGone);
      return;
    }
    setState(() => selected = found);
    if (!displayOf(context).split) {
      await showPage<void>(
        context,
        Subpage(
          context.words.appTabNotes,
          NoteTabs(
            widget.session,
            found,
            NotePreview(
              found,
              open: display ? null : () => open(found, expected: saved),
            ),
          ),
        ),
      );
    }
  }

  Future<void> tool(String choice) async {
    final repo = widget.session.notebook;
    if (choice == 'export' && !display) {
      final id = index.exportBook;
      if (index.book != null && id == null) return;
      await showPage<void>(
        context,
        ExportPage(widget.session.api, book: id, title: index.book),
        location: const ReaderLocation(['export'], 'Export'),
      );
      return;
    }
    if (choice == 'review') {
      await index.load(all: true);
      if (!mounted) return;
      if (index.error != null || index.more) {
        toast(context, context.words.clientStillLoadingYourCardsTryAgainIn);
        return;
      }
    }
    final page = switch (choice) {
      'review' => CardRound(repo, index.due),
      'suggestions' => NoteSuggestions(repo),
      _ => Drafts(widget.session.notes),
    };
    await showPage<void>(
      context,
      page,
      location: choice == 'suggestions'
          ? const ReaderLocation(['note-suggestions'], 'Suggestions')
          : null,
    );
    if (mounted) widget.session.refresh();
  }

  Future<void> open(Json item, {SavedTarget? expected}) async {
    if (opening) return;
    setState(() => selected = item);
    final book = item['bookId'] as String?;
    if (book == null || display) {
      if (!displayOf(context).split) {
        await showPage<void>(
          context,
          Subpage(
            context.words.appTabNotes,
            NoteTabs(widget.session, item, NotePreview(item)),
          ),
        );
      }
      return;
    }
    if (item['placement'] == 'review') {
      await showPage<void>(
        context,
        NoteSuggestions(widget.session.notebook, book: book),
        location: ReaderLocation(['place-notes', book], 'Place notes'),
      );
      if (mounted) widget.session.refresh();
      return;
    }
    setState(() => opening = true);
    Json? next;
    try {
      final notes = widget.session.notes;
      final latest = await notes.all(book);
      if (!mounted) return;
      final original = latest.where((n) => n.id == item['id']).firstOrNull;
      if (expected != null &&
          (original == null ||
              original.revision != expected.revision ||
              original.bookId != expected.book)) {
        toast(context, context.words.notesSavedNoteGone);
        refresh();
        return;
      }
      if (original == null) {
        refresh();
        return;
      }
      final saved = await showPage<bool>(
        context,
        AnnotationEditor(
          notes,
          original: original,
          wrap: (child) => NoteTabs(widget.session, {
            ...item,
            'revision': original.revision,
            'quote': original.quote,
            'body': original.body,
            'href': '${original.href}#${original.start}',
            'placement': original.placement,
          }, child),
          sidebar: (confirm) => Scaffold(
            backgroundColor: Tones.of(context).raised,
            body: SafeArea(
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 10),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Padding(
                      padding: const EdgeInsets.all(18),
                      child: text(context.words.appTabNotes, 26, book: true),
                    ),
                    Expanded(
                      child: ListenableBuilder(
                        listenable: index,
                        builder: (c, _) => NoteList(
                          index,
                          (other) async {
                            if (other['id'] == item['id'] ||
                                !await confirm() ||
                                !c.mounted) {
                              return;
                            }
                            next = other;
                            Navigator.pop(c, false);
                          },
                          selected: item,
                          compact: true,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
      if (saved == true && mounted) widget.session.refresh();
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => opening = false);
    }
    if (mounted && next != null) await open(next!);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: index,
    builder: (c, _) {
      final d = displayOf(c), tv = d.couch;
      final list = index.visible;
      final focus =
          list.where((n) => n['id'] == selected?['id']).firstOrNull ??
          list.firstOrNull;
      final split = d.split;
      final browse = NoteBrowser(
        index: index,
        search: search,
        display: display,
        opening: opening,
        split: split,
        focus: focus,
        hide: () => setState(() => collapsed = true),
        open: open,
        peek: (note) {
          if (mounted) setState(() => selected = note);
        },
        tool: tool,
      );
      return Padding(
        padding: EdgeInsets.fromLTRB(d.inset, tv ? 36 : 14, d.inset, 0),
        child: split
            ? Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (!collapsed || tv) ...[
                    SizedBox(
                      width: tv
                          ? 570
                          : d.w >= 1100
                          ? 360
                          : 285,
                      child: browse,
                    ),
                    VerticalDivider(
                      width: tv ? 52 : 26,
                      color: Tones.of(context).surface(context),
                    ),
                  ] else
                    IconButton(
                      tooltip: context.words.clientShowNotes,
                      onPressed: () => setState(() => collapsed = false),
                      icon: const Icon(Icons.view_sidebar_outlined),
                    ),
                  Expanded(
                    child: Center(
                      child: ConstrainedBox(
                        constraints: BoxConstraints(maxWidth: tv ? 1040 : 820),
                        child: focus == null
                            ? Center(
                                child: Icon(
                                  Icons.edit_note,
                                  size: 52,
                                  color: Tones.of(context).surface(context),
                                ),
                              )
                            : NoteTabs(
                                widget.session,
                                focus,
                                NotePreview(
                                  focus,
                                  review: index.isDue(focus)
                                      ? () => tool('review')
                                      : null,
                                  open: !display && focus['bookId'] != null
                                      ? () => open(focus)
                                      : null,
                                ),
                                key: ValueKey(focus['id']),
                              ),
                      ),
                    ),
                  ),
                ],
              )
            : Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 745),
                  child: browse,
                ),
              ),
      );
    },
  );
}
