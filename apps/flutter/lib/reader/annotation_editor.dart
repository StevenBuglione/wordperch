import 'dart:async';

import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter/foundation.dart' show defaultTargetPlatform, kIsWeb;
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/note_drafts.dart';
import '../data/notebook.dart';
import '../data/notes.dart';
import '../domain/note_draft.dart';
import '../domain/study_entry.dart';
import '../domain/study_forms.dart';
import '../kit.dart';
import '../ui/clear_top.dart';
import '../ui/editor/manuscript.dart';
import '../ui/editor/manuscript_view.dart';
import '../ui/glass_menu.dart';
import '../ui/leave_page.dart';
import '../ui/menu_button.dart';
import '../ui/riding_title.dart';
import '../ui/spoken_barrier.dart';
import '../ui/spoken_turn.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'note_comparison.dart';
import 'note_history.dart';
import 'notes/draft_line.dart';
import 'notes/writing.dart';
import 'notes/writing_bar.dart';
import 'study/entry_controls.dart';
import 'study/entry_hints.dart';
import 'wide/beside.dart';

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
  late StudyEntry entry = _left?.entry ?? StudyEntry.parse(source);
  late EntryFormat format = entry.format;
  late final prompt = TextEditingController(text: entry.front);
  late final field = TextEditingController(
    text: format == EntryFormat.note ? entry.front : entry.back,
  );
  bool? sidebarVisible;
  bool keep = true;
  final promptFocus = FocusNode(), fieldFocus = FocusNode();
  List<String> people = const [];
  @override
  void initState() {
    super.initState();
    history.addListener(refreshHistory);
    promptHistory.addListener(refreshHistory);
    if (!accessible &&
        !kIsWeb &&
        defaultTargetPlatform == TargetPlatform.android) {
      FocusManager.instance.addEarlyKeyEventHandler(_selectAll);
    }
    unawaited(loadPeople());
    if (widget.notes.drafts case final drafts?) unawaited(_recall(drafts));
  }

  static const _pause = Duration(seconds: 1);
  static const _longestUnkept = Duration(seconds: 5);
  NoteDraft? _left;
  late bool _ready = widget.notes.drafts == null;
  bool _over = false;
  Annotation? _savedSoFar;
  Timer? _resting, _writingOn;
  AppLifecycleListener? _life;
  Annotation? get _noted => widget.original ?? widget.draft;
  bool get _changedElsewhere =>
      widget.original != null && (_left?.changedSince(source) ?? false);

  NotePlace get _place => switch ((_noted, widget.passage)) {
    (final note?, _) => (
      book: note.bookId,
      href: note.href,
      start: note.start,
      end: note.end,
    ),
    (_, final p) => (
      book: p!.book,
      href: p.href,
      start: widget.sectionBase + p.start,
      end: widget.sectionBase + p.end,
    ),
  };

  Future<void> _recall(NoteDrafts drafts) async {
    final note = _noted;
    final found = await drafts.find(
      note?.id,
      orAt: note == null ? _place : null,
    );
    if (!mounted) return;
    setState(() {
      if (found == null || !found.entry.changedFrom(source)) {
        if (found != null) unawaited(drafts.drop(found.id));
      } else {
        _left = found;
        if (note == null && found.isNew) id = found.id;
      }
      _ready = true;
    });
    prompt.addListener(_wrote);
    field.addListener(_wrote);
    _life = AppLifecycleListener(onInactive: () => unawaited(_leftAlone()));
  }

  void _wrote() {
    if (_over) return;
    _resting?.cancel();
    _resting = Timer(_pause, _keepDraft);
    _writingOn ??= Timer(_longestUnkept, _keepDraft);
  }

  Future<void> _leftAlone() async {
    if (!accessible) await manuscript.lettersArrived();
    if (mounted) _keepDraft();
  }

  void _noLongerWaiting() {
    _resting?.cancel();
    _writingOn?.cancel();
    _writingOn = null;
  }

  void _keepDraft() {
    _noLongerWaiting();
    final drafts = widget.notes.drafts;
    if (drafts == null || !_ready || _over) return;
    final note = _savedSoFar ?? _noted, p = widget.passage, left = _left;
    unawaited(
      drafts.keep(
        NoteDraft(
          id: note?.id ?? id,
          place: _place,
          quote: _noted?.quote ?? p!.text.substring(p.start, p.end),
          source: _savedSoFar?.body ?? left?.source ?? source,
          revision: note == null ? null : left?.revision ?? note.revision,
          entry: current,
        ),
      ),
    );
    if (left != null && left.id != (note?.id ?? id)) {
      unawaited(drafts.drop(left.id));
    }
  }

  void _dropDraft() {
    _noLongerWaiting();
    final drafts = widget.notes.drafts;
    if (drafts == null) return;
    for (final one in {_noted?.id ?? id, ?_left?.id}) {
      unawaited(drafts.drop(one));
    }
  }

  void _finished() {
    _over = true;
    _dropDraft();
  }

  Future<void> _discardLeft() async {
    if (saving || !await _wordsArrived() || !mounted) return;
    _dropDraft();
    final before = StudyEntry.parse(source);
    prompt.text = before.front;
    field.text = before.format == EntryFormat.note ? before.front : before.back;
    setState(() {
      entry = before;
      format = before.format;
      keep = true;
      _left = null;
    });
  }

  Annotation get _startedFrom {
    final note = widget.original!, left = _left;
    return left == null || !_changedElsewhere
        ? note
        : note.at(left.revision ?? 1);
  }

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
    } on ApiFailure catch (_) {}
  }

  StudyEntry get current => StudyEntry(
    format,
    format == EntryFormat.note ? field.text : prompt.text,
    back: format == EntryFormat.note ? '' : field.text,
    suffix: keep ? entry.suffix : '',
  );
  Future<void> changeFormat(EntryFormat next) async {
    if (next == format || saving || !await _wordsArrived()) return;
    final converted = current.convert(next);
    prompt.text = converted.front;
    field.text = next == EntryFormat.note ? converted.front : converted.back;
    setState(() => format = next);
    if (widget.notes.drafts != null) _wrote();
  }

  final accessible = SemanticsBinding.instance.semanticsEnabled;
  final history = UndoHistoryController(),
      promptHistory = UndoHistoryController();
  final historyChanges = ValueNotifier(0);
  bool pendingHistory = false;

  void refreshHistory() {
    if (pendingHistory) return;
    pendingHistory = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      pendingHistory = false;
      if (mounted) historyChanges.value++;
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  late final manuscript = Manuscript(field);
  late final scroll = af.EditorScrollController(editorState: manuscript.state);
  String id = const Uuid().v4();
  bool saving = false;
  bool _arriving = false;

  Future<bool> _wordsArrived() async {
    if (accessible) return true;
    if (_arriving) return false;
    _arriving = true;
    await manuscript.lettersArrived();
    _arriving = false;
    return mounted;
  }

  bool comparing = false;
  bool get dirty => current.changedFrom(source);
  @override
  void dispose() {
    if (_resting?.isActive ?? false) _keepDraft();
    _life?.dispose();
    FocusManager.instance.removeEarlyKeyEventHandler(_selectAll);
    history.dispose();
    promptHistory.dispose();
    historyChanges.dispose();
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

  String? get _unready => !current.complete
      ? context.words.clientFillInBothPartsBeforeSaving
      : current.body.length > 8000
      ? context.words.clientShortenThisAnnotationTo8000Characters
      : null;

  Future<Annotation> _send(String body) async {
    if (_savedSoFar case final saved?) return widget.notes.edit(saved, body);
    if (widget.draft case final draft?) {
      return Notebook(widget.notes).finish(draft, body);
    }
    final p = widget.passage;
    if (p == null) return widget.notes.edit(_startedFrom, body);
    return widget.notes.create(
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
  }

  static const _sendsForLateLetters = 1;

  Future<void> save() async {
    if (saving) return;
    _keepDraft();
    if (!await _wordsArrived() || !mounted) return;
    if (_unready case final why?) return toast(context, why);
    setState(() => saving = true);
    try {
      for (var late = 0; late <= _sendsForLateLetters; late++) {
        final body = current.body;
        _keepDraft();
        final saved = await _send(body);
        final whole = saved.body == body || saved.body == body.trim();
        if (!mounted) {
          if (whole) _finished();
          return;
        }
        if (widget.notes.queue?.conflict(saved.id) != null) {
          if (whole) _finished();
          setState(() => comparing = true);
          return;
        }
        if (saved.body == current.body || saved.body == current.body.trim()) {
          _finished();
          widget.onSaved?.call(saved.id);
          return leavePage(context, true);
        }
        if (whole) {
          setState(() {
            _savedSoFar = saved;
            _left = null;
          });
          _keepDraft();
        }
        if (!whole || _unready != null) break;
      }
      toast(context, context.words.clientAnEarlierVersionWasSavedYourCurrent);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  Future<bool> canLeave() async {
    final leaving = await _mayLeave();
    if (leaving) _finished();
    return leaving;
  }

  Future<bool> _mayLeave() async {
    if (saving || !await _wordsArrived() || !mounted) return false;
    if (!dirty) return true;
    if (phoneWriting(context)) {
      return writingDecision(
        context,
        title: (w) => w.commonDiscardChanges,
        accept: (w) => w.commonDiscard,
        cancel: (w) => w.settingsKeepWriting,
        destructive: true,
      );
    }
    return await showSpokenDialog<bool>(
          context: context,
          builder: (c) => AlertDialog(
            title: Text(c.words.commonDiscardChanges),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(c, false),
                child: Text(c.words.settingsKeepWriting),
              ),
              TextButton(
                onPressed: () => Navigator.pop(c, true),
                child: Text(c.words.commonDiscard),
              ),
            ],
          ),
        ) ==
        true;
  }

  Future<void> leave() async {
    if (await canLeave() && mounted) leavePage(context, false);
  }

  Future<void> option(NoteOption chosen) async {
    if (chosen == NoteOption.history) {
      if (!await _wordsArrived() || !mounted) return;
      if (dirty) {
        toast(context, context.words.clientSaveThisNoteBeforeOpeningItsHistory);
        return;
      }
      if (await showWriting(
                context,
                NoteHistory(widget.notes, widget.original!),
                history: true,
                location: ReaderLocation(['note-history', widget.original!.id]),
              ) ==
              true &&
          mounted) {
        leavePage(context, true);
      }
    } else if (chosen == NoteOption.delete) {
      if (!await confirmNote(
            context,
            (w) => w.clientDeleteThisNote,
            (w) => w.clientTheHighlightAndItsRevisionsWillAlso,
            (w) => w.settingsDelete,
            destructive: true,
          ) ||
          !mounted) {
        return;
      }
      setState(() => saving = true);
      try {
        await Notebook(widget.notes).remove(widget.original!);
        _finished();
        if (mounted) leavePage(context, true);
      } on Object catch (e) {
        if (mounted) {
          setState(() => saving = false);
          toast(context, humanError(e));
        }
      }
    }
  }

  Widget _wrap(Widget child) => widget.wrap?.call(child) ?? child;
  bool get autoFocus {
    final d = displayOf(context);
    if (d.short && widget.original != null) return false;
    return widget.passage == null ||
        widget.changeBook != null ||
        d.name == 'web';
  }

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
  String get promptName => format == EntryFormat.flashcard
      ? context.words.studyFieldNameQuestion
      : context.words.studyFieldNameIdea;

  Widget fieldTitle(String name) => ExcludeSemantics(
    child: text(name, 16, color: gold, phone: PhoneText.body),
  );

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
        if (phoneWriting(context))
          WritingQuote(quote, limit: 3, prominent: displayOf(context).mobile)
        else
          text(
            '“$quote”',
            20,
            book: true,
            color: muted,
            lines: 3,
            height: 1.32,
          ),
        if (_left != null)
          DraftLine(
            _changedElsewhere
                ? context.words.notesDraftChangedElsewhere
                : context.words.notesDraftKept,
            discard: saving ? null : _discardLeft,
          ),
        gap(16),
        if (!displayOf(context).short ||
            MediaQuery.viewInsetsOf(context).bottom == 0) ...[
          EntryControls(widget.forms, format, saving ? null : changeFormat),
          gap(16),
        ],
        if (format != EntryFormat.note) ...[
          fieldTitle(promptName),
          gap(8),
          Semantics(
            key: ValueKey(format),
            label: promptName,
            child: TextField(
              controller: prompt,
              undoController: promptHistory,
              focusNode: promptFocus,
              autofocus: autoFocus,
              minLines: 1,
              maxLines: 4,
              decoration: InputDecoration(
                hintText: format == EntryFormat.flashcard
                    ? context.words.studyFieldQuestion
                    : context.words.studyFieldIdea,
              ),
            ),
          ),
          gap(12),
          fieldTitle(format.fieldName(context.words)),
          gap(8),
        ],
      ],
    ),
  );
  @override
  Widget build(BuildContext context) {
    if (!_ready) return ColoredBox(color: Tones.of(context).canvas);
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
    final display = displayOf(context);
    final split = widget.sidebar != null && display.split;
    final showList = split && (sidebarVisible ?? !display.portraitTablet);
    final phone = phoneWriting(context);
    final status = MediaQuery.paddingOf(context).top;
    final sidebar = split
        ? IconButton(
            tooltip: !showList
                ? context.words.clientShowNotes
                : context.words.clientHideNotes,
            onPressed: () => setState(() => sidebarVisible = !showList),
            icon: const WpGlyph(Icons.view_sidebar_outlined),
          )
        : null;
    final title = format != EntryFormat.note
        ? format.title(context.words)
        : widget.original != null
        ? context.words.notesEditNote
        : context.words.notesNewNote;
    final editor = PopScope<bool>(
      canPop: false,
      onPopInvokedWithResult: (did, _) {
        if (!did) unawaited(leave());
      },
      child: RidingTitles(
        child: BesideGround(
          Scaffold(
            backgroundColor: BesideList.of(context) != null
                ? Colors.transparent
                : phone
                ? Tones.of(context).raised
                : null,
            extendBodyBehindAppBar: phone,
            appBar: phone
                ? WritingBar(
                    sidebar: sidebar,
                    title: title,
                    saving: saving,
                    close: leave,
                    save: save,
                    history: history,
                    changes: historyChanges,
                    promptHistory: promptHistory,
                    promptFocus: promptFocus,
                    manuscript: accessible ? null : manuscript,
                    option: original == null ? null : option,
                  )
                : AppBar(
                    leading: IconButton(
                      tooltip: context.words.commonClose,
                      icon: const WpGlyph(Icons.close),
                      onPressed: leave,
                    ),
                    titleSpacing: 0,
                    title: Text(
                      title,
                      style: type(17, bold: true, color: Tones.of(context).ink),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    actions: [
                      ?sidebar,
                      IconButton(
                        tooltip: context.words.readerUndo,
                        onPressed: saving
                            ? null
                            : accessible
                            ? history.undo
                            : manuscript.undo,
                        icon: const WpGlyph(Icons.undo),
                      ),
                      if (widget.original != null && !saving)
                        GlassMenuButton<NoteOption>(
                          label: context.words.notesNoteOptions,
                          choose: option,
                          width: 520,
                          items: [
                            GlassMenuItem(
                              NoteOption.history,
                              context.words.clientVersionHistory,
                              Icons.history,
                            ),
                            GlassMenuItem(
                              NoteOption.delete,
                              context.words.clientDeleteNote,
                              Icons.delete_outline,
                              destructive: true,
                            ),
                          ],
                          child: const SizedBox.square(
                            dimension: 56,
                            child: Center(child: WpGlyph(Icons.more_horiz)),
                          ),
                        ),
                      TextButton(
                        onPressed: saving ? null : save,
                        child: Text(
                          saving
                              ? context.words.commonSaving
                              : context.words.commonSave,
                        ),
                      ),
                    ],
                  ),
            body: SpokenTurn(
              1,
              child: SafeArea(
                top: !phone,
                bottom: !phone,
                child: _wrap(
                  Center(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 780),
                      child: Padding(
                        padding: EdgeInsets.symmetric(
                          horizontal: phone ? 20 : 24,
                        ),
                        child: Builder(
                          builder: (context) {
                            final edge = phone
                                ? MediaQuery.paddingOf(context)
                                : EdgeInsets.zero;
                            return ClearTop(
                              enabled: phone,
                              clock: status,
                              child: accessible
                                  ? ListView(
                                      padding: EdgeInsets.only(
                                        top: edge.top,
                                        bottom: edge.bottom,
                                      ),
                                      children: [
                                        header(quote),
                                        Semantics(
                                          key: ValueKey(format),
                                          label: format.fieldName(
                                            context.words,
                                          ),
                                          child: TextField(
                                            undoController: history,
                                            controller: field,
                                            focusNode: fieldFocus,
                                            autofocus:
                                                autoFocus &&
                                                format == EntryFormat.note,
                                            minLines: format == EntryFormat.note
                                                ? 7
                                                : 4,
                                            maxLines: null,
                                            textAlignVertical:
                                                TextAlignVertical.top,
                                            style: type(
                                              phone ? 17 : 19,
                                              height: phone ? 1.36 : 1.48,
                                              color: Tones.of(context).ink,
                                            ),
                                            decoration: InputDecoration(
                                              hintText: format.hint(
                                                context.words,
                                              ),
                                            ),
                                          ),
                                        ),
                                        hints,
                                      ],
                                    )
                                  : ManuscriptView(
                                      manuscript,
                                      displayOf(context),
                                      scroll,
                                      plainHint: format.hint(context.words),
                                      headingHint:
                                          context.words.pagesHintHeading,
                                      focus: fieldFocus,
                                      autoFocus:
                                          autoFocus &&
                                          format == EntryFormat.note,
                                      footer: phone
                                          ? Padding(
                                              padding: EdgeInsets.only(
                                                top: 16,
                                                bottom: edge.bottom,
                                              ),
                                              child: hints,
                                            )
                                          : hints,
                                      header: Padding(
                                        padding: EdgeInsets.only(top: edge.top),
                                        child: header(quote),
                                      ),
                                    ),
                            );
                          },
                        ),
                      ),
                    ),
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
          if (showList) ...[
            SizedBox(width: 286, child: widget.sidebar!(canLeave)),
            const VerticalDivider(width: 1),
          ],
          Expanded(key: const ValueKey('editor'), child: editor),
        ],
      ),
    );
  }
}
