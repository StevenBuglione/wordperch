import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../domain/note_facts.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../speech/dictation.dart';
import '../../ui/couch/standing.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../note_review.dart';
import '../notebook_index.dart';
import 'note_page.dart';
import 'panes.dart';
import 'rows.dart';
import 'veil.dart';

typedef VisitNote = Future<void> Function(Json note);

class CouchNotes extends StatefulWidget {
  const CouchNotes(
    this.session, {
    required this.active,
    required this.visit,
    this.speech,
    super.key,
  });
  final LibrarySession session;
  final bool active;
  final VisitNote visit;
  final Dictation? speech;

  @override
  State<CouchNotes> createState() => CouchNotesState();
}

class CouchNotesState extends State<CouchNotes> {
  static const _undoTime = Duration(seconds: 8);
  late final index = NotebookIndex(widget.session.notebook)
    ..addListener(_changed);
  final _panes = GlobalKey<CouchPanesState>();
  final _sources = <String?, FocusNode>{};
  final _notes = <String, FocusNode>{};
  final _going = <String, Timer>{};
  Timer? _settle;
  String? _source;
  bool _reading = false;

  @override
  void initState() {
    super.initState();
    if (widget.active) index.reset();
    unawaited(index.load(all: true));
  }

  @override
  void didUpdateWidget(CouchNotes oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.active && !oldWidget.active) _refresh();
    if (!widget.active && oldWidget.active) _finish();
  }

  @override
  void dispose() {
    _settle?.cancel();
    _finish();
    index
      ..removeListener(_changed)
      ..dispose();
    for (final node in [..._sources.values, ..._notes.values]) {
      node.dispose();
    }
    super.dispose();
  }

  void _changed() {
    if (mounted) setState(() {});
  }

  void _refresh() {
    index.reset();
    unawaited(index.load(all: true));
  }

  void _finish() {
    for (final id in [..._going.keys]) {
      _going.remove(id)?.cancel();
      unawaited(_erase(id));
    }
  }

  Future<void> _erase(String id) async {
    try {
      await widget.session.notes.submit({'kind': 'delete', 'id': id});
      if (mounted) _refresh();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  void _delete(String id) {
    setState(() {
      _going[id] = Timer(_undoTime, () {
        final at = _notes[id];
        if (at?.hasFocus ?? false) {
          if (!at!.nextFocus()) at.previousFocus();
        }
        setState(() => _going.remove(id));
        _gone.add(id);
        unawaited(_erase(id));
      });
    });
  }

  final _gone = <String>{};

  void _keep(String id) => setState(() => _going.remove(id)?.cancel());

  bool back() => _panes.currentState?.back() ?? false;

  Future<void> show(String id) async {
    if (!index.catalog.byId.containsKey(id)) await index.load(all: true);
    final note = index.catalog.byId[id];
    if (!mounted || note == null) return;
    setState(() => _source = note.source);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _notes[id]?.requestFocus();
      if (mounted) unawaited(_read(note));
    });
  }

  Future<void> review() async {
    if (index.more) await index.load(all: true);
    if (!mounted) return;
    await showPage<void>(
      context,
      CardRound(widget.session.notebook, index.due),
    );
    if (mounted) _refresh();
  }

  void _putAway() {
    if (_reading) Navigator.of(context).popUntil((route) => route.isFirst);
  }

  Future<void> _read(NoteFacts note) async {
    _reading = true;
    final done = await showPage<CouchNoteDeed>(
      context,
      CouchNotePage(
        widget.session,
        note,
        visit: () {
          _reading = false;
          return widget.visit(note.note);
        },
        speech: widget.speech,
      ),
    );
    _reading = false;
    if (!mounted) return;
    if (done == CouchNoteDeed.deleted) _delete(note.id);
    if (done == CouchNoteDeed.added) _refresh();
  }

  void _look(String? source, bool focused) {
    _settle?.cancel();
    if (!focused || source == _source) return;
    _settle = Timer(const Duration(milliseconds: 240), () {
      if (mounted) setState(() => _source = source);
    });
  }

  void _enter(String? source) {
    setState(() => _source = source);
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => _panes.currentState?.toDetail(),
    );
  }

  List<NoteFacts> get _shown => [
    for (final note in index.catalog.filter(
      '',
      source: _source,
      order: _source == null ? NoteOrder.recent : NoteOrder.chapter,
    ))
      if (!_gone.contains(note.id)) note,
  ];

  FocusNode _node<K>(Map<K, FocusNode> nodes, K key) =>
      nodes.putIfAbsent(key, () => FocusNode(debugLabel: 'Notebook'));

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    if (index.catalog.entries.isEmpty) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: const EdgeInsets.only(left: CouchRow.inset),
            child: couchTitle(words.appTabNotes),
          ),
          Expanded(
            child: index.loading
                ? const Center(child: CircularProgressIndicator())
                : index.error != null
                ? CouchRetry(humanError(index.error!), _refresh)
                : CouchNote(
                    words.couchNoNotes,
                    words.couchNoNotesHow,
                    icon: Icons.bookmark_outline,
                  ),
          ),
        ],
      );
    }
    return CouchVeil(
      words.couchVeilNotes,
      active: widget.active,
      closed: _putAway,
      child: CouchPanes(
        key: _panes,
        home: () => _sources[_source],
        list: _books(context),
        detail: _entries(context),
      ),
    );
  }

  Widget _books(BuildContext context) {
    final words = context.words;
    final due = index.due.length;
    final books = index.sources;
    return ListView(
      padding: EdgeInsets.only(
        top: CouchScroll.lead,
        bottom: CouchScroll.foot(context),
      ),
      children: [
        Padding(
          padding: const EdgeInsets.only(left: CouchRow.inset, bottom: 18),
          child: couchTitle(words.appTabNotes),
        ),
        CouchRow(
          words.couchAllNotes,
          () => _enter(null),
          value: '${index.catalog.entries.length - _gone.length}',
          here: _source == null,
          focusNode: _node(_sources, null),
          focusChanged: (on) => _look(null, on),
        ),
        if (due > 0)
          CouchRow(
            words.clientReviewCards,
            () => unawaited(review()),
            value: '$due',
            icon: Icons.style_outlined,
          ),
        if (books.isNotEmpty) couchLabel(words.couchByBook),
        for (final book in books)
          CouchRow(
            book.book,
            () => _enter(book.source),
            value: '${index.catalog.sources[book.source]?.length ?? 0}',
            here: _source == book.source,
            focusNode: _node(_sources, book.source),
            focusChanged: (on) => _look(book.source, on),
          ),
      ],
    );
  }

  Widget _entries(BuildContext context) {
    final words = context.words;
    final notes = _shown;
    final local = MaterialLocalizations.of(context);
    return ListView.builder(
      key: ValueKey(_source),
      padding: EdgeInsets.only(
        top: CouchScroll.lead,
        bottom: CouchScroll.foot(context),
      ),
      itemCount: notes.length + 1,
      itemBuilder: (context, i) {
        if (i == 0) {
          return Padding(
            padding: const EdgeInsets.fromLTRB(
              CouchRow.inset,
              14,
              CouchRow.inset,
              20,
            ),
            child: Semantics(
              header: true,
              child: text(
                _source == null ? words.couchAllNotes : notes.first.book,
                CouchText.head,
                bold: true,
                tracking: -.6,
                lines: 1,
              ),
            ),
          );
        }
        final note = notes[i - 1];
        if (_going.containsKey(note.id)) {
          return CouchRow(
            words.couchNoteDeleted,
            () => _keep(note.id),
            value: words.readerUndo,
            icon: Icons.replay,
            focusNode: _node(_notes, note.id),
            key: ValueKey(note.id),
          );
        }
        final body = previewOf(note);
        final quote = note.quote.trim();
        final where = [
          if (_source == null && note.book.isNotEmpty) note.book,
          if (note.location.isNotEmpty) note.location,
          if (note.time > 1000000)
            local.formatMediumDate(
              DateTime.fromMillisecondsSinceEpoch(note.time * 1000),
            ),
        ].join('  ·  ');
        return CouchEntry(
          quote: quote,
          note: body,
          where: where,
          run: () => unawaited(_read(note)),
          focusNode: _node(_notes, note.id),
          key: ValueKey(note.id),
        );
      },
    );
  }
}

String previewOf(NoteFacts note) => noteText(note.body).trim();

class CouchRetry extends StatelessWidget {
  const CouchRetry(this.problem, this.again, {super.key});
  final String problem;
  final VoidCallback again;

  @override
  Widget build(BuildContext context) => Center(
    child: Column(
      mainAxisSize: MainAxisSize.min,
      spacing: 28,
      children: [
        text(problem, CouchText.body, align: TextAlign.center),
        action(
          context.words.commonTryAgain,
          Icons.refresh,
          again,
          tv: true,
          first: true,
        ),
      ],
    ),
  );
}

class CouchEntry extends StatelessWidget {
  const CouchEntry({
    required this.quote,
    required this.note,
    required this.where,
    required this.run,
    this.focusNode,
    super.key,
  });
  final String quote, note, where;
  final VoidCallback run;
  final FocusNode? focusNode;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 24),
    child: Press(
      [quote, note, where].where((part) => part.isNotEmpty).join('. '),
      run,
      Builder(
        builder: (context) => DecoratedBox(
          decoration: BoxDecoration(
            color: Tones.of(
              context,
            ).ink.withValues(alpha: Standing.of(context) ? .2 : .07),
            borderRadius: BorderRadius.circular(UiCorner.group),
          ),
          child: _words(),
        ),
      ),
      focusNode: focusNode,
      radius: UiCorner.group,
      look: FocusLook.lift,
      grow: false,
    ),
  );

  Widget _words() => Padding(
    padding: const EdgeInsets.symmetric(
      horizontal: CouchRow.inset,
      vertical: 22,
    ),
    child: SizedBox(
      width: double.infinity,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 10,
        children: [
          if (quote.isNotEmpty)
            text(quote, CouchText.name, book: true, lines: 3, height: 1.4),
          if (note.isNotEmpty)
            text(
              note.replaceAll(RegExp(r'\s*\n\s*'), ' '),
              CouchText.body,
              lines: 2,
              height: 1.35,
            ),
          text(where, CouchText.small, color: muted, lines: 1),
        ],
      ),
    ),
  );
}
