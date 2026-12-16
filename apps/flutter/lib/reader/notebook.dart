import 'notes/empty.dart';
import 'package:flutter/services.dart';
import '../domain/note_facts.dart';
import 'device_style.dart';
import 'note_history.dart';
import 'notes/detail.dart';
import 'notes/practice.dart';
import 'notes/toolbar.dart';
import 'notes/create.dart';
import '../data/catalog.dart';
import 'shelves.dart';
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
  const NotebookPage(
    this.session, {
    this.read,
    this.visit,
    this.ask,
    this.details,
    this.inspect,
    this.library,
    this.hasBook = false,
    super.key,
  });
  final BookAction? read, details;
  final ValueChanged<bool>? inspect;
  final VoidCallback? library;
  final bool hasBook;
  final void Function(CatalogBook, String, String?)? visit;
  final void Function(CatalogBook, String?)? ask;
  final LibrarySession session;
  @override
  State<NotebookPage> createState() => NotebookPageState();
}

class NotebookPageState extends State<NotebookPage> {
  late final index = NotebookIndex(widget.session.notebook);
  final search = TextEditingController();
  final find = FocusNode(debugLabel: 'Find notes');
  String? selected;
  bool _inspect = false;

  void updateChrome(bool value) {
    if (value == _inspect) return;
    _inspect = value;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _inspect == value) widget.inspect?.call(value);
    });
  }

  SavedTarget? shortcutTarget;
  bool opening = false, expanded = false;
  bool get display => widget.session.api.isDisplay;
  @override
  void initState() {
    super.initState();
    widget.session.addListener(refresh);
    FocusManager.instance.addEarlyKeyEventHandler(_shortcut);
    index.restorePins();
    index.reset();
    index.load(all: true);
  }

  @override
  void dispose() {
    FocusManager.instance.removeEarlyKeyEventHandler(_shortcut);
    widget.session.removeListener(refresh);
    index.dispose();
    find.dispose();
    search.dispose();
    super.dispose();
  }

  void refresh() {
    index.reset();
    index.load(all: true);
  }

  // Tab navigation can own the focus even while the note list is visible.
  // Never intercept a field in another tab, menu, or editor route.
  KeyEventResult _shortcut(KeyEvent event) {
    if (event is! KeyDownEvent ||
        event.logicalKey != LogicalKeyboardKey.keyF ||
        !mounted ||
        !TickerMode.valuesOf(context).enabled ||
        ModalRoute.isCurrentOf(context) != true ||
        index.catalog.entries.isEmpty) {
      return KeyEventResult.ignored;
    }
    final keyboard = HardwareKeyboard.instance;
    if (!const SingleActivator(
          LogicalKeyboardKey.keyF,
          control: true,
        ).accepts(event, keyboard) &&
        !const SingleActivator(
          LogicalKeyboardKey.keyF,
          meta: true,
        ).accepts(event, keyboard)) {
      return KeyEventResult.ignored;
    }
    if (back()) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) find.requestFocus();
      });
    } else {
      find.requestFocus();
    }
    return KeyEventResult.handled;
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
    select(found, expected: saved);
  }

  void select(Json item, {SavedTarget? expected}) {
    if (!mounted) return;
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      selected = item['id'] as String;
      shortcutTarget = expected;
      expanded = true;
    });
  }

  void tag(String name) {
    setState(() => expanded = false);
    index.narrow(NoteFilter.all, null);
    search.text = '#$name';
    index.query(search.text);
  }

  bool get split {
    final d = displayOf(context);
    return d.couch || (d.w >= 845 && d.h >= 525);
  }

  bool back() {
    if (split || !expanded) return false;
    setState(() => expanded = false);
    return true;
  }

  void link(Json other) {
    if (!index.visible.any((n) => n['id'] == other['id'])) {
      search.clear();
      index.narrow(NoteFilter.all, null);
      index.query('');
    }
    select(other);
  }

  Future<void> route(Json n, {bool ask = false, String? question}) async {
    final id = n['bookId'] as String?;
    if (opening || id == null) return;
    if (!ask && n['placement'] == 'review') {
      if (!display) await open(n);
      return;
    }
    setState(() => opening = true);
    try {
      final book = CatalogBook.fromJson(
        (await widget.session.catalog.details(id))['book'] as Json,
      );
      if (!mounted || book.id != id || !TickerMode.valuesOf(context).enabled) {
        return;
      }
      final href = n['href'] as String?;
      if (ask) {
        widget.ask?.call(book, question);
      } else if (href != null) {
        widget.visit?.call(book, href, n['quote'] as String?);
      } else {
        widget.details?.call(book);
      }
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => opening = false);
    }
  }

  Future<void> createNote() async {
    if (display || opening) return;
    CatalogBook? read;
    String? id;
    final saved = await showPage<bool>(
      context,
      CreateNote(
        widget.session,
        index.exportBook,
        (v) => id = v,
        (book) => read = book,
      ),
    );
    if (!mounted) return;
    if (read != null) widget.read?.call(read!);
    if (saved == true && id != null) {
      search.clear();
      index.narrow(NoteFilter.all, null);
      index.query('');
      widget.session.refresh();
      select({'id': id});
    }
  }

  Future<void> tool(String choice) async {
    final repo = widget.session.notebook;
    if (choice == 'reload') {
      refresh();
      return;
    }
    final style = StyleScope.of(context);
    if (choice == 'compactNotes' || choice == 'connections') {
      style?.change(
        (s) => s.setChrome(
          s.chrome.change(
            choice,
            !s.chrome.enabled(choice, fallback: choice == 'connections'),
          ),
        ),
      );
      return;
    }
    if (NoteOrder.values.any((v) => v.name == choice)) {
      final name = choice.toUpperCase();
      setState(() => index.order = NoteOrder.parse(name));
      style?.change((s) => s.setChrome(s.chrome.change('noteOrder', name)));
      return;
    }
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
    if (choice == 'review' || choice == 'practice') {
      await index.load(all: true);
      if (!mounted) return;
      if (index.error != null || index.more) {
        toast(context, context.words.clientStillLoadingYourCardsTryAgainIn);
        return;
      }
    }
    if (choice == 'practice') {
      if (index.visible.isEmpty) return;
      final next = await showPage<Json>(context, PracticeNotes(index.visible));
      if (mounted && next != null) link(next);
      return;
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

  Future<void> open(
    Json item, {
    SavedTarget? expected,
    bool history = false,
  }) async {
    if (opening) return;
    setState(() => selected = item['id'] as String);
    final book = item['bookId'] as String?;
    if (book == null || display) return;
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
      if (history) {
        final restored = await showPage<bool>(
          context,
          NoteHistory(notes, original),
        );
        if (restored == true && mounted) widget.session.refresh();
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
      final d = displayOf(c), tv = d.couch, short = d.short;
      final style = StyleScope.of(context);
      if (style != null) {
        index.order = NoteOrder.parse(style.settings.chrome.noteOrder);
      }
      final list = index.visible;
      final chosen = list.where((n) => n['id'] == selected).firstOrNull;
      final focus = chosen ?? (split ? list.firstOrNull : null);
      final detail = split || (expanded && chosen != null);
      final single = !split && detail;
      updateChrome(single);
      final empty =
          index.catalog.entries.isEmpty &&
          !index.loading &&
          index.error == null;
      final field = NoteSearch(index, search, find);
      final browse = NoteBrowser(
        widget.session,
        index,
        search: short ? null : field,
        split: split,
        focus: focus,
        tag: tag,
        open: (n) {
          select(n);
          if (tv && n['href'] != null) route(n);
        },
        peek: (n) {
          if (mounted && n['id'] != selected) {
            setState(() => selected = n['id'] as String);
          }
        },
      );
      final side = single
          ? 0.0
          : tv
          ? 96.0
          : short
          ? 14.0
          : d.mobile
          ? 20.0
          : 40.0;
      return CallbackShortcuts(
        bindings: {
          if (!split && detail)
            const SingleActivator(LogicalKeyboardKey.escape): back,
        },
        child: Center(
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: tv ? 1920 : 1500),
            child: Padding(
              padding: EdgeInsets.symmetric(horizontal: side).copyWith(
                bottom: single || short || d.mobile
                    ? 0
                    : tv
                    ? 42
                    : 30,
              ),
              child: LayoutBuilder(
                builder: (c, box) {
                  final small = box.maxHeight < (tv ? 290 : 152);

                  return Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      if (!single &&
                          (!small || short && box.maxHeight >= 62)) ...[
                        NotesToolbar(
                          index,
                          create: display || tv ? null : createNote,
                          tool: tool,
                          opening: opening,
                          split: split,
                          inline: short && !empty ? field : null,
                        ),
                        gap(
                          tv
                              ? 24
                              : short
                              ? 4
                              : 14,
                        ),
                      ],
                      if (empty)
                        Expanded(
                          child: EmptyNotebook(
                            widget.session,
                            create: display || tv ? null : createNote,
                            library: widget.library,
                            hasBook: widget.hasBook,
                          ),
                        )
                      else
                        Expanded(
                          child: Row(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              if (!single)
                                Expanded(flex: tv ? 94 : 88, child: browse),
                              if (split) gap(tv ? 52 : 30),
                              if (detail)
                                Expanded(
                                  key: const ValueKey('detail'),
                                  flex: 123,
                                  child: focus == null
                                      ? const SizedBox.shrink()
                                      : preview(focus),
                                ),
                            ],
                          ),
                        ),
                    ],
                  );
                },
              ),
            ),
          ),
        ),
      );
    },
  );

  Widget preview(Json item) {
    final facts = index.catalog.byId[item['id']]!;
    final editable =
        !display &&
        !displayOf(context).couch &&
        item['bookId'] != null &&
        item['revision'] != null;
    final saved = shortcutTarget?.id == facts.id ? shortcutTarget : null;
    return NoteDetail(
      widget.session,
      index,
      facts,
      key: ValueKey(facts.id),
      back: split ? null : back,
      edit: editable ? () => open(item, expected: saved) : null,
      history: editable && !facts.unplaced
          ? () => open(item, expected: saved, history: true)
          : null,
      read: item['bookId'] != null && (!display || !facts.unplaced)
          ? () => route(item)
          : null,
      ask:
          widget.session.reader.canAsk &&
              widget.ask != null &&
              item['bookId'] != null
          ? (q) => route(item, ask: true, question: q)
          : null,
      tag: tag,
      related: link,
    );
  }
}
