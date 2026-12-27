import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/notebook/page_writer.dart' show UndoResult;
import '../../data/notebook/pages_remote.dart';
import '../../domain/notebook/note_page.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../notebook/titles.dart';
import 'jacket.dart';
import 'notes.dart' show CouchRetry;
import 'panes.dart';
import 'reading.dart';
import 'rows.dart';
import 'side.dart';

class CouchPageChanges extends StatefulWidget {
  const CouchPageChanges(this.session, this.card, {super.key});
  final LibrarySession session;
  final PageCard card;

  @override
  State<CouchPageChanges> createState() => _CouchPageChangesState();
}

class _CouchPageChangesState extends State<CouchPageChanges> {
  List<PastChange>? _changes;
  bool _unread = false, _undoing = false;

  @override
  void initState() {
    super.initState();
    widget.session.pages.addListener(_read);
    unawaited(_read());
  }

  @override
  void dispose() {
    widget.session.pages.removeListener(_read);
    super.dispose();
  }

  Future<void> _read() async {
    try {
      final changes = await widget.session.pages.remote.history(widget.card.id);
      if (!mounted) return;
      setState(() {
        _changes = changes;
        _unread = false;
      });
    } on ApiFailure catch (_) {
      if (mounted) setState(() => _unread = _changes == null);
    }
  }

  Future<void> _ask(PastChange change) async {
    final sure = await showCouchSide<bool>(
      context,
      Builder(
        builder: (context) {
          final words = context.words;
          return Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: CouchRow.inset,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 16,
                    children: [
                      text(words.couchUndoAsk, CouchText.head, bold: true),
                      text(_said(words, change), CouchText.body),
                      text(words.couchUndoNote, CouchText.body, color: muted),
                    ],
                  ),
                ),
                gap(32),
                CouchRow(
                  words.notebookLookUndo,
                  () => Navigator.pop(context, true),
                  icon: Icons.undo,
                ),
                CouchRow(
                  words.couchKeepChange,
                  () => Navigator.pop(context, false),
                  icon: Icons.check,
                  first: true,
                ),
              ],
            ),
          );
        },
      ),
    );
    if (sure == true && mounted) await _undo(change);
  }

  Future<void> _undo(PastChange change) async {
    if (_undoing) return;
    _undoing = true;
    final done = await widget.session.pages.undo(
      change.id,
      page: widget.card.id,
    );
    _undoing = false;
    if (!mounted) return;
    final words = context.words;
    toast(context, switch (done) {
      UndoResult.some => words.pagesUndoneSome,
      UndoResult.expired => words.pagesUndoGone,
      UndoResult.unreachable => words.pagesUndoLater,
      UndoResult.nothing || UndoResult.all => words.couchUndone,
    });
    await _read();
  }

  static String _said(ReaderStrings words, PastChange change) {
    final told = change.summary?.trim() ?? '';
    if (told.isNotEmpty) return told;
    return switch ((change.madePage, change.byReader)) {
      (true, true) => words.couchMadeByYou,
      (true, false) => words.couchMadeByPerch,
      (false, true) => words.couchChangedByYou,
      (false, false) => words.couchChangedByPerch,
    };
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final changes = _changes;
    return CouchSheet(
      widget.session,
      book: widget.card.book,
      title: pageTitle(words, widget.card),
      child: _unread
          ? CouchRetry(words.pagesUnread, () => unawaited(_read()))
          : changes == null
          ? const Center(child: CircularProgressIndicator())
          : changes.isEmpty
          ? CouchNote(words.couchNothingChanged, null, icon: Icons.history)
          : CouchReading([
              (
                key: const ValueKey('head'),
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(
                    ReadStep.inset,
                    0,
                    ReadStep.inset,
                    30,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 14,
                    children: [
                      couchTitle(words.couchWhatChanged),
                      text(
                        pageTitle(words, widget.card),
                        CouchText.body,
                        color: muted,
                        lines: 1,
                      ),
                    ],
                  ),
                ),
              ),
              for (final (i, change) in changes.indexed)
                (
                  key: ValueKey(change.id),
                  child: _change(context, change, first: i == 0),
                ),
            ]),
    );
  }

  Widget _change(
    BuildContext context,
    PastChange change, {
    required bool first,
  }) {
    final words = context.words;
    final at = DateTime.fromMillisecondsSinceEpoch(change.made);
    final when = [
      sayDay(context, change.made),
      MaterialLocalizations.of(
        context,
      ).formatTimeOfDay(TimeOfDay.fromDateTime(at)),
      if (!change.byReader && change.summary?.trim().isNotEmpty == true)
        words.pagesByWordPerch,
    ].join('  ·  ');
    final said = _said(words, change);
    if (change.undone || change.madePage) {
      return Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: CouchRow.inset,
          vertical: 18,
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 5,
          children: [
            text(
              said,
              CouchText.body,
              weight: FontWeight.w600,
              color: change.undone ? muted : white,
            ),
            text(
              change.undone ? '${words.couchUndone}  ·  $when' : when,
              CouchText.small,
              color: muted,
            ),
          ],
        ),
      );
    }
    return CouchRow(
      said,
      () => unawaited(_ask(change)),
      detail: when,
      value: words.notebookLookUndo,
      first: first,
      lines: 4,
    );
  }
}
