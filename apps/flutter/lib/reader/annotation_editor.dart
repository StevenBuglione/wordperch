import 'i18n/language.dart';
import 'note_comparison.dart';
import '../domain/study_entry.dart';
import '../data/notebook.dart';
import 'note_history.dart';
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
  StudyEntry get current => StudyEntry(
    format,
    format == EntryFormat.note ? field.text : prompt.text,
    back: field.text,
    suffix: entry.suffix,
  );
  void changeFormat(EntryFormat next) {
    if (next == format) return;
    if (next == EntryFormat.note) {
      field.text = [
        prompt.text,
        field.text,
      ].where((s) => s.isNotEmpty).join('\n\n');
    } else if (format == EntryFormat.note) {
      prompt.clear();
    }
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
  bool get dirty => current.body != source;
  @override
  void dispose() {
    history.dispose();
    if (!accessible) {
      scroll.dispose();
      manuscript.dispose();
    }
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
    } else {
      changeFormat(EntryFormat.values.byName(name));
    }
  }

  Widget _wrap(Widget child) => widget.wrap?.call(child) ?? child;
  Widget header(String quote) => Column(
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
          icon: const Icon(Icons.menu_book_outlined),
          label: Text(
            '${widget.bookTitle} · ${context.words.notesChangeBook}',
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
        ),
      text('“$quote”', 20, book: true, color: muted, lines: 3, height: 1.32),
      gap(16),
      if (format != EntryFormat.note) ...[
        TextField(
          controller: prompt,
          enabled: !saving,
          minLines: 1,
          maxLines: 3,
          decoration: InputDecoration(
            labelText: format == EntryFormat.flashcard
                ? context.words.studyFieldNameQuestion
                : context.words.studyFieldNameIdea,
          ),
        ),
        gap(12),
        if (!accessible)
          text(
            format == EntryFormat.flashcard
                ? context.words.studyAnswer
                : context.words.clientWhyItMatters,
            16,
            color: gold,
          ),
        gap(8),
      ],
    ],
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
            icon: const Icon(Icons.close),
            onPressed: leave,
          ),
          titleSpacing: 0,
          title: Text(
            format != EntryFormat.note
                ? format.label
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
                icon: const Icon(Icons.view_sidebar_outlined),
              ),
            IconButton(
              tooltip: context.words.readerUndo,
              onPressed: saving
                  ? null
                  : accessible
                  ? history.undo
                  : manuscript.undo,
              icon: const Icon(Icons.undo),
            ),
            PopupMenuButton<String>(
              tooltip: context.words.notesNoteOptions,
              enabled: !saving,
              onSelected: option,
              itemBuilder: (_) => [
                for (final f in EntryFormat.values)
                  CheckedPopupMenuItem(
                    value: f.name,
                    checked: f == format,
                    child: Text(f.label),
                  ),
                if (widget.original != null) ...[
                  const PopupMenuDivider(),
                  PopupMenuItem(
                    value: 'History',
                    child: Text(context.words.clientVersionHistory),
                  ),
                  PopupMenuItem(
                    value: 'Delete',
                    child: Text(context.words.clientDeleteNote),
                  ),
                ],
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
                              undoController: history,
                              controller: field,
                              enabled: !saving,
                              minLines: 5,
                              maxLines: null,
                              textAlignVertical: TextAlignVertical.top,
                              style: type(
                                19,
                                height: 1.48,
                                color: Tones.of(context).ink,
                              ),
                              decoration: InputDecoration(
                                labelText: switch (format) {
                                  EntryFormat.note => 'Note text',
                                  EntryFormat.flashcard => 'Answer',
                                  EntryFormat.reflection => 'Why it matters',
                                },
                                alignLabelWithHint: true,
                              ),
                            ),
                          ],
                        )
                      : ManuscriptView(
                          manuscript,
                          displayOf(context),
                          scroll,
                          (_) {},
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
