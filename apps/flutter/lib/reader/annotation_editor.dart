import '../ui/wp_glyph.dart';
import '../data/api.dart';
import '../domain/study_forms.dart';
import 'study/entry_controls.dart';
import 'study/entry_hints.dart';
import 'i18n/language.dart';
import 'note_comparison.dart';
import '../domain/study_entry.dart';
import '../data/notebook.dart';
import 'note_history.dart';
import 'package:flutter/foundation.dart' show defaultTargetPlatform, kIsWeb;
import 'package:flutter/services.dart';
import 'package:flutter/semantics.dart';
import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';
import '../data/notes.dart';
import '../features/notebook/manuscript.dart';
import '../features/notebook/manuscript_view.dart';
import '../kit.dart';
import 'components.dart';

typedef Passage = ({
  String book,
  String href,
  String text,
  int start,
  int end,
  int? chapter,
});

class AnnotationEditor extends StatefulWidget {
  const AnnotationEditor(
    this.notes, {
    this.original,
    this.passage,
    this.sectionBase = 0,
    this.forms = StudyForms.defaults,
    this.topics = const [],
    this.onSaved,
    this.bookTitle,
    this.changeBook,
    this.draft,
    this.sidebar,
    this.wrap,
    super.key,
  }) : assert(
         (original != null ? 1 : 0) +
                 (passage != null ? 1 : 0) +
                 (draft != null ? 1 : 0) ==
             1,
       );
  final Annotations notes;
  final StudyForms forms;
  final List<String> topics;
  final Annotation? original, draft;
  final Widget Function(Future<bool> Function() allow)? sidebar;
  final Passage? passage;
  final int sectionBase;
  final ValueChanged<String>? onSaved;
  final String? bookTitle;
  final VoidCallback? changeBook;
  final Widget Function(Widget child)? wrap;
  @override
  State<AnnotationEditor> createState() => _AnnotationEditor();
}

class _AnnotationEditor extends State<AnnotationEditor> {
  late final source = widget.original?.body ?? widget.draft?.body ?? '';
  late final entry = StudyEntry.parse(source);
  late EntryFormat format = entry.format;
  late final prompt = TextEditingController(text: entry.front);
  late final field = TextEditingController(
    text: format == EntryFormat.note ? entry.front : entry.back,
  );
  bool collapsed = false;
  bool keep = true;
  final promptFocus = FocusNode(), fieldFocus = FocusNode();
  List<String> people = const [];
  @override
  void initState() {
    super.initState();
    if (!accessible &&
        !kIsWeb &&
        defaultTargetPlatform == TargetPlatform.android) {
      FocusManager.instance.addEarlyKeyEventHandler(_selectAll);
    }
    loadPeople();
  }

  // Android can mark an existing word as composing on focus.
  // AppFlowy then suppresses shortcuts before they reach its select-all command.
  // Explicit selection across paragraphs ends that composition in the editor.
  KeyEventResult _selectAll(KeyEvent event) {
    if (saving ||
        !fieldFocus.hasPrimaryFocus ||
        event is! KeyDownEvent ||
        !const SingleActivator(
          LogicalKeyboardKey.keyA,
          control: true,
        ).accepts(event, HardwareKeyboard.instance)) {
      return KeyEventResult.ignored;
    }
    return af.selectAllCommand.execute(manuscript.state);
  }

  Future<void> loadPeople() async {
    final book =
        widget.passage?.book ?? (widget.original ?? widget.draft!).bookId;
    try {
      final names = await widget.notes.people(book);
      if (mounted && names.isNotEmpty) setState(() => people = names);
    } on ApiFailure {
      // X-Ray can be unavailable offline or for an unindexed book.
    }
  }

  StudyEntry get current => StudyEntry(
    format,
    format == EntryFormat.note ? field.text : prompt.text,
    back: format == EntryFormat.note ? '' : field.text,
    suffix: keep ? entry.suffix : '',
  );
  void changeFormat(EntryFormat next) {
    if (next == format || saving) return;
    final converted = current.convert(next);
    prompt.text = converted.front;
    field.text = next == EntryFormat.note ? converted.front : converted.back;
    setState(() => format = next);
  }

  // A screen reader needs a native multiline editing semantics node. Avoid
  // a second asynchronous writer projecting over the user's live IME state.
  final accessible = SemanticsBinding.instance.semanticsEnabled;
  final history = UndoHistoryController();
  late final manuscript = Manuscript(field);
  late final scroll = af.EditorScrollController(editorState: manuscript.state);
  final id = const Uuid().v4();
  bool saving = false;
  bool comparing = false;
  bool get dirty => current.changedFrom(source);
  @override
  void dispose() {
    FocusManager.instance.removeEarlyKeyEventHandler(_selectAll);
    history.dispose();
    if (!accessible) {
      scroll.dispose();
      manuscript.dispose();
    }
    promptFocus.dispose();
    fieldFocus.dispose();
    prompt.dispose();
    field.dispose();
    super.dispose();
  }

  Future<void> save() async {
    if (saving) return;
    final body = current.body;
    if (!current.complete) {
      toast(context, context.words.clientFillInBothPartsBeforeSaving);
      return;
    }
    if (body.length > 8000) {
      toast(context, context.words.clientShortenThisAnnotationTo8000Characters);
      return;
    }
    setState(() => saving = true);
    final p = widget.passage;
    try {
      final saved = widget.draft != null
          ? await Notebook(widget.notes).finish(widget.draft!, body)
          : p == null
          ? await widget.notes.edit(widget.original!, body)
          : await widget.notes.create(
              p.book,
              href: p.href,
              text: p.text,
              start: p.start,
              end: p.end,
              chapter: p.chapter,
              sectionBase: widget.sectionBase,
              body: body,
              id: id,
            );
      if (!mounted) return;
      if (widget.notes.queue?.conflict(saved.id) != null) {
        setState(() => comparing = true);
        return;
      }
      if (saved.body != current.body && saved.body != current.body.trim()) {
        toast(context, context.words.clientAnEarlierVersionWasSavedYourCurrent);
      } else {
        widget.onSaved?.call(saved.id);
        Navigator.pop(context, true);
      }
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  Future<bool> canLeave() async {
    if (saving) return false;
    return !dirty ||
        await showDialog<bool>(
              context: context,
              builder: (c) => AlertDialog(
                title: Text(context.words.commonDiscardChanges),
                actions: [
                  TextButton(
                    onPressed: () => Navigator.pop(c, false),
                    child: Text(context.words.settingsKeepWriting),
                  ),
                  TextButton(
                    onPressed: () => Navigator.pop(c, true),
                    child: Text(context.words.commonDiscard),
                  ),
                ],
              ),
            ) ==
            true;
  }

  Future<void> leave() async {
    if (await canLeave() && mounted) Navigator.pop(context, false);
  }

  Future<void> option(String name) async {
    if (name == 'History') {
      if (dirty) {
        toast(context, context.words.clientSaveThisNoteBeforeOpeningItsHistory);
        return;
      }
      if (await showPage<bool>(
                context,
                NoteHistory(widget.notes, widget.original!),
                location: ReaderLocation([
                  'note-history',
                  widget.original!.id,
                ], 'Note history'),
              ) ==
              true &&
          mounted) {
        Navigator.pop(context, true);
      }
    } else if (name == 'Delete') {
      if (!await confirmNote(
            context,
            context.words.clientDeleteThisNote,
            context.words.clientTheHighlightAndItsRevisionsWillAlso,
            context.words.settingsDelete,
          ) ||
          !mounted) {
        return;
      }
      setState(() => saving = true);
      try {
        await Notebook(widget.notes).remove(widget.original!);
        if (mounted) Navigator.pop(context, true);
      } catch (e) {
        if (mounted) {
          setState(() => saving = false);
          toast(context, humanError(e));
        }
      }
    }
  }

  Widget _wrap(Widget child) => widget.wrap?.call(child) ?? child;
  bool get autoFocus =>
      widget.passage == null ||
      widget.changeBook != null ||
      displayOf(context).name == 'web';
  Widget get hints => EntryHints(
    prompt: prompt,
    field: field,
    promptFocus: promptFocus,
    fieldFocus: fieldFocus,
    manuscript: accessible ? null : manuscript,
    draft: () => current,
    tags: widget.topics,
    people: people,
    offerTags: widget.forms.tags(format),
    marker: entry.suffix.trim().replaceFirst('#', ''),
    keep: keep,
    onKeep: saving ? null : (v) => setState(() => keep = v),
  );
  // The excerpt and the tabs must not expand the question's semantic
  // hit target. Otherwise WebKit and Chromium can tap a tab instead.
  Widget header(String quote) => Semantics(
    container: true,
    explicitChildNodes: true,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        gap(14),
        if (widget.changeBook case final VoidCallback change)
          TextButton.icon(
            onPressed: saving
                ? null
                : () async {
                    if (await canLeave() && mounted) change();
                  },
            icon: const WpGlyph(Icons.menu_book_outlined),
            label: Text(
              '${widget.bookTitle} · ${context.words.notesChangeBook}',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        text('“$quote”', 20, book: true, color: muted, lines: 3, height: 1.32),
        gap(16),
        if (!displayOf(context).short ||
            MediaQuery.viewInsetsOf(context).bottom == 0) ...[
          EntryControls(widget.forms, format, saving ? null : changeFormat),
          gap(16),
        ],
        if (format != EntryFormat.note) ...[
          TextField(
            key: ValueKey(format),
            controller: prompt,
            focusNode: promptFocus,
            autofocus: autoFocus,
            enabled: !saving,
            minLines: 1,
            maxLines: 4,
            decoration: InputDecoration(
              hintText: format == EntryFormat.flashcard
                  ? context.words.studyFieldQuestion
                  : context.words.studyFieldIdea,
              labelText: format == EntryFormat.flashcard
                  ? context.words.studyFieldNameQuestion
                  : context.words.studyFieldNameIdea,
            ),
          ),
          gap(12),
          if (!accessible)
            text(format.fieldName(context.words), 16, color: gold),
          gap(8),
        ],
      ],
    ),
  );
  @override
  Widget build(BuildContext context) {
    final p = widget.passage;
    final original = widget.original;
    final conflict = original == null
        ? null
        : widget.notes.queue?.conflict(original.id);
    if (conflict != null && (comparing || !dirty)) {
      return NoteComparison(widget.notes, conflict);
    }
    final quote = p == null
        ? (widget.original ?? widget.draft)!.quote
        : p.text.substring(p.start, p.end);
    final split = widget.sidebar != null && displayOf(context).split;
    final editor = PopScope<bool>(
      canPop: false,
      onPopInvokedWithResult: (did, _) {
        if (!did) leave();
      },
      child: Scaffold(
        appBar: AppBar(
          leading: IconButton(
            tooltip: context.words.commonClose,
            icon: const WpGlyph(Icons.close),
            onPressed: leave,
          ),
          titleSpacing: 0,
          title: Text(
            format != EntryFormat.note
                ? format.title(context.words)
                : widget.original != null
                ? context.words.notesEditNote
                : context.words.notesNewNote,
            style: type(17, bold: true, color: Tones.of(context).ink),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          actions: [
            if (split)
              IconButton(
                tooltip: collapsed
                    ? context.words.clientShowNotes
                    : context.words.clientHideNotes,
                onPressed: () => setState(() => collapsed = !collapsed),
                icon: const WpGlyph(Icons.view_sidebar_outlined),
              ),
            IconButton(
              tooltip: context.words.readerUndo,
              onPressed: saving
                  ? null
                  : accessible
                  ? history.undo
                  : manuscript.undo,
              icon: const WpGlyph(Icons.undo),
            ),
            if (widget.original != null)
              PopupMenuButton<String>(
                tooltip: context.words.notesNoteOptions,
                enabled: !saving,
                onSelected: option,
                itemBuilder: (_) => [
                  PopupMenuItem(
                    value: 'History',
                    child: Text(context.words.clientVersionHistory),
                  ),
                  PopupMenuItem(
                    value: 'Delete',
                    child: Text(context.words.clientDeleteNote),
                  ),
                ],
              ),
            TextButton(
              onPressed: saving ? null : save,
              child: Text(
                saving ? context.words.commonSaving : context.words.commonSave,
              ),
            ),
          ],
        ),
        body: SafeArea(
          child: _wrap(
            Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 780),
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 24),
                  child: accessible
                      ? ListView(
                          children: [
                            header(quote),
                            TextField(
                              // A thought and an answer have different semantics.
                              // Do not hand a new field the old browser input.
                              key: ValueKey(format),
                              undoController: history,
                              controller: field,
                              focusNode: fieldFocus,
                              autofocus:
                                  autoFocus && format == EntryFormat.note,
                              enabled: !saving,
                              minLines: format == EntryFormat.note ? 7 : 4,
                              maxLines: null,
                              textAlignVertical: TextAlignVertical.top,
                              style: type(
                                19,
                                height: 1.48,
                                color: Tones.of(context).ink,
                              ),
                              decoration: InputDecoration(
                                labelText: format.fieldName(context.words),
                                hintText: format.hint(context.words),
                                alignLabelWithHint: true,
                              ),
                            ),
                            hints,
                          ],
                        )
                      : ManuscriptView(
                          manuscript,
                          displayOf(context),
                          scroll,
                          (_) {},
                          plainHint: format.hint(context.words),
                          focus: fieldFocus,
                          autoFocus: autoFocus && format == EntryFormat.note,
                          footer: hints,
                          editable: !saving,
                          header: header(quote),
                        ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.keyS, control: true): save,
        const SingleActivator(LogicalKeyboardKey.keyS, meta: true): save,
      },
      child: Row(
        children: [
          if (split && !collapsed) ...[
            SizedBox(width: 286, child: widget.sidebar!(canLeave)),
            const VerticalDivider(width: 1),
          ],
          Expanded(key: const ValueKey('editor'), child: editor),
        ],
      ),
    );
  }
}
