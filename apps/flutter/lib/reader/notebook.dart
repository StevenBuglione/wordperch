import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../domain/note_facts.dart';
import '../domain/proposal/local.dart';
import '../domain/study_shortcuts.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'note_browser.dart';
import 'note_list.dart';
import 'notebook_index.dart';
import 'notes/choosing.dart';
import 'notes/detail.dart';
import 'notes/empty.dart';
import 'notes/errands.dart';
import 'notes/hold.dart';
import 'notes/suggestion_preview.dart';
import 'notes/toolbar.dart';
import 'notes/workspace.dart';
import 'rereads.dart';
import 'shelves.dart';

class NotebookPage extends StatefulWidget {
  const NotebookPage(
    this.session, {
    this.read,
    this.visit,
    this.ask,
    this.details,
    this.inspect,
    this.busy,
    this.library,
    this.hasBook = false,
    super.key,
  });
  final BookAction? read, details;
  final ValueChanged<bool>? inspect, busy;
  final VoidCallback? library;
  final bool hasBook;
  final void Function(CatalogBook, String, String?)? visit;
  final void Function(CatalogBook, String?)? ask;
  final LibrarySession session;
  @override
  State<NotebookPage> createState() => NotebookPageState();
}

class NotebookPageState extends State<NotebookPage>
    with
        NotesChoosing<NotebookPage>,
        NotesErrands<NotebookPage>,
        Rereads<NotebookPage> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => refresh();

  @override
  late final index = NotebookIndex(widget.session.notebook);
  @override
  final search = TextEditingController();
  final find = FocusNode(debugLabel: 'Find notes');
  @override
  LibrarySession get session => widget.session;
  @override
  NotesWays get ways => (
    read: widget.read,
    details: widget.details,
    visit: widget.visit,
    ask: widget.ask,
  );
  @override
  String? selected;
  ({String id, GlobalKey tabs}) reading = (id: '', tabs: GlobalKey());
  bool hideList = false;
  bool browsing = false;
  bool _inspect = false, _busy = false;
  void updateChrome(bool value) {
    if (value == _inspect) return;
    _inspect = value;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _inspect == value) widget.inspect?.call(value);
    });
  }

  void updateBusy(bool value) {
    if (value == _busy) return;
    _busy = value;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _busy == value) widget.busy?.call(value);
    });
  }

  SavedTarget? shortcutTarget;
  @override
  bool expanded = false;
  @override
  void initState() {
    super.initState();
    FocusManager.instance.addEarlyKeyEventHandler(_shortcut);
    unawaited(index.restorePins());
    index.reset();
    unawaited(index.load(all: true));
  }

  @override
  void dispose() {
    FocusManager.instance.removeEarlyKeyEventHandler(_shortcut);
    index.dispose();
    find.dispose();
    search.dispose();
    super.dispose();
  }

  Future<int>? _suggestionCount;
  Future<int> _countSuggestions() async {
    try {
      return (await widget.session.notebook.suggestions()).length;
    } on Object catch (_) {
      return 0;
    }
  }

  @override
  void refresh() {
    _suggestionCount = null;
    index.reset();
    unawaited(index.load(all: true));
  }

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
    if (!browsing || expanded) {
      setState(() {
        browsing = true;
        hideList = false;
        if (!split) expanded = false;
      });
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

  Future<void> show(String id) async {
    search.clear();
    index.query('');
    index.narrow(NoteFilter.all, null);
    if (!index.catalog.byId.containsKey(id)) await index.load(all: true);
    if (!mounted) return;
    final found = index.catalog.byId[id]?.note;
    if (found != null) select(found);
  }

  @override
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
    setState(() {
      expanded = false;
      if (displayOf(context).readerChrome) browsing = true;
    });
    index.narrow(NoteFilter.all, null);
    search.text = '#$name';
    index.query(search.text);
  }

  bool get split => displayOf(context).couch;

  bool back() {
    if (chosen != null) {
      setState(() => chosen = null);
      return true;
    }
    if (!expanded) {
      if (!browsing || !displayOf(context).readerChrome) return false;
      find.unfocus();
      search.clear();
      index.query('');
      index.narrow(NoteFilter.all, null);
      setState(() => browsing = false);
      return true;
    }
    setState(() => expanded = false);
    return true;
  }

  @override
  void link(Json other) {
    if (!index.visible.any((n) => n['id'] == other['id'])) {
      search.clear();
      index.narrow(NoteFilter.all, null);
      index.query('');
    }
    select(other);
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
      final selectedItem = list.where((n) => n['id'] == selected).firstOrNull;
      final recent =
          (!short || d.readerChrome) &&
          !expanded &&
          (chosen == null || d.readerChrome) &&
          !browsing &&
          !index.filtering &&
          index.order == NoteOrder.recent &&
          index.visible.isNotEmpty;
      final focus = selectedItem ?? (split ? list.firstOrNull : null);
      final detail = split || (expanded && selectedItem != null);
      final single = !split && detail;
      final collapsible = split && !tv && chosen == null && focus != null;
      updateChrome(single);
      updateBusy(single || chosen != null);
      final empty =
          index.catalog.entries.isEmpty &&
          !index.loading &&
          index.error == null;
      final field = NoteSearch(index, search, find);
      final searching = d.readerChrome && browsing && chosen == null && !empty;
      final browse = NoteBrowser(
        widget.session,
        index,
        search: short || searching ? null : field,
        leading:
            !display &&
                !tv &&
                chosen == null &&
                index.catalog.entries.isNotEmpty
            ? SuggestionSummary(
                _suggestionCount ??= _countSuggestions(),
                () => tool('suggestions'),
              )
            : null,
        split: split,
        focus: focus,
        tag: tag,
        chosen: chosen,
        open: (n) {
          if (chosen != null) {
            choose(n);
            return;
          }
          select(n);
          if (tv && n['href'] != null) unawaited(route(n));
        },
        hold: _hold,
        peek: (n) {
          if (mounted && n['id'] != selected) {
            setState(() => selected = n['id'] as String);
          }
        },
      );
      return CallbackShortcuts(
        bindings: {
          if (single ||
              chosen != null ||
              split && expanded ||
              d.readerChrome && browsing)
            const SingleActivator(LogicalKeyboardKey.escape): back,
        },
        child: NoteWorkspace(
          hideList: collapsible && hideList,
          split: split && !recent,
          single: single,
          held: !recent || chosen != null,
          inset: searching ? 6 : 18,
          toolbar: NotesToolbar(
            index,
            recent: recent && chosen == null,
            cancelSearch: searching ? back : null,
            showBrowser: () {
              setState(() {
                browsing = recent;
                if (!recent) {
                  expanded = false;
                  hideList = false;
                }
              });
              if (browsing) {
                WidgetsBinding.instance.addPostFrameCallback((_) {
                  if (mounted) find.requestFocus();
                });
              }
            },
            hideList: hideList,
            toggleList: collapsible
                ? () => setState(() => hideList = !hideList)
                : null,
            create: display || tv ? null : createNote,
            tool: tool,
            chosen: chosen?.length,
            opening: opening,
            split: split,
            inline: searching || (short && !empty && !recent) ? field : null,
          ),
          empty: empty
              ? EmptyNotebook(
                  widget.session,
                  create: display || tv ? null : createNote,
                  library: widget.library,
                  hasBook: widget.hasBook,
                )
              : null,
          browse: recent
              ? Center(
                  child: ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: tv
                          ? NotesToolbar.tvWidth
                          : NotesToolbar.recentWidth,
                    ),
                    child: NoteList(
                      index,
                      browse.open,
                      chosen: chosen,
                      session: widget.session,
                      recent: true,
                      hold: _hold,
                      select:
                          d.readerChrome && !display && !tv && chosen == null
                          ? startWith
                          : null,
                      leading: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [?browse.leading],
                      ),
                    ),
                  ),
                )
              : d.roomy
              ? Center(
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(
                      maxWidth: NotesToolbar.recentWidth,
                    ),
                    child: browse,
                  ),
                )
              : browse,
          detail: focus == null ? const SizedBox.shrink() : preview(focus),
        ),
      );
    },
  );

  ({VoidCallback? edit, VoidCallback? history, VoidCallback? read}) _deeds(
    Json item,
    NoteFacts facts,
  ) {
    final editable =
        !display &&
        !displayOf(context).couch &&
        item['bookId'] != null &&
        item['revision'] != null;
    final saved = shortcutTarget?.id == facts.id ? shortcutTarget : null;
    return (
      edit: editable ? () => open(item, expected: saved) : null,
      history: editable && !facts.unplaced
          ? () => open(item, expected: saved, history: true)
          : null,
      read: item['bookId'] != null && (!display || !facts.unplaced)
          ? () => route(item)
          : null,
    );
  }

  NoteDeeds? _hold(Json item) {
    final facts = index.catalog.byId[item['id']];
    if (!displayOf(context).mobile || display || facts == null) return null;
    final (:edit, :history, :read) = _deeds(item, facts);
    return (
      pin: index.pins.known
          ? (pinned) =>
                unawaited(pinNote(context, index, facts.id, pinned: pinned))
          : null,
      history: history,
      edit: edit,
      read: read,
      select: selectable(facts) ? () => startWith(item) : null,
    );
  }

  Widget preview(Json item) {
    final facts = index.catalog.byId[item['id']]!;
    if (reading.id != facts.id) reading = (id: facts.id, tabs: GlobalKey());
    final (:edit, :history, :read) = _deeds(item, facts);
    return NoteDetail(
      widget.session,
      index,
      facts,
      key: ValueKey(facts.id),
      back: split ? null : back,
      edit: edit,
      history: history,
      read: read,
      ask:
          widget.session.reader.canAsk &&
              widget.ask != null &&
              item['bookId'] != null
          ? (q) => route(item, ask: true, question: q)
          : null,
      tag: tag,
      related: link,
      tabs: reading.tabs,
    );
  }
}
