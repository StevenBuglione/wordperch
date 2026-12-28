import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/note_changes.dart';
import '../../../domain/note_facts.dart';
import '../../../domain/proposal/local.dart';
import '../../../domain/proposal/validation.dart';
import '../../../domain/study_entry.dart';
import '../../../kit.dart';
import '../../../ui/readable_text.dart';
import '../../../ui/wp_glyph.dart';
import '../../components.dart';
import '../../i18n/language.dart';
import '../placed.dart';
import 'card.dart';
import 'words.dart';

class ProposalPage extends StatefulWidget {
  const ProposalPage(
    this.selection,
    this.store,
    this.visit, {
    required this.onRun,
    super.key,
  });
  final NoteSelection selection;
  final VoidCallback onRun;
  final NoteChanges store;
  final ValueChanged<Json> visit;
  @override
  State<ProposalPage> createState() => _Review();
}

class _Review extends State<ProposalPage> {
  CheckedProposal? proposal;
  final included = <String>{};
  final runs = <String, ChangeRun>{};
  bool asText = false, busy = false;
  Retold? statusSaid;
  String? get status => statusSaid?.call(shownWords);
  bool get started => runs.isNotEmpty;
  List<ChangeRun> get applied => runs.values.where((r) => r.canUndo).toList();
  bool has(ChangeStatus status) => runs.values.any((r) => r.status == status);

  void suggest() => setState(() {
    proposal = checkProposal(
      proposeLocally(widget.selection),
      widget.selection,
    );
  });
  Future<void> transact(Future<Retold?> Function() action) async {
    if (busy) return;
    widget.onRun();
    setState(() => busy = true);
    try {
      statusSaid = await action();
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> apply() => transact(() async {
    for (final change in proposal!.changes) {
      if (!mounted || !included.contains(change.key)) continue;
      final run = runs.putIfAbsent(
        change.key,
        () => ChangeRun(change, widget.store),
      );
      await run.apply();
    }
    if (has(ChangeStatus.waiting)) {
      return (ReaderStrings w) => w.notesProposalWaiting;
    }
    if (has(ChangeStatus.conflict)) {
      return (ReaderStrings w) => w.notesProposalConflict;
    }
    final count = applied.length;
    return (ReaderStrings w) => w.notesProposalApplied(count, count);
  });
  Future<void> resolve(String key, bool add) => transact(() async {
    final run = runs[key]!;
    await run.resolve(add);
    return (ReaderStrings w) => switch (run.status) {
      ChangeStatus.applied => w.notesProposalAddedNewer,
      ChangeStatus.kept => w.notesProposalLeft,
      _ => run.message == null ? null : w.notice(run.message!),
    };
  });
  Future<void> undo(List<ChangeRun> items) => transact(() async {
    for (final run in items) {
      if (!mounted) break;
      await run.undo();
    }
    final failed = items
        .where((v) => v.status != ChangeStatus.undone)
        .firstOrNull;
    return (ReaderStrings w) => failed == null
        ? w.notesProposalUndone
        : failed.message == null
        ? null
        : w.notice(failed.message!);
  });

  Widget footer(ReaderStrings w) {
    final n = included.length;
    void finish() => Navigator.pop(context, started);
    if (busy) return const LinearProgressIndicator();
    return Wrap(
      alignment: WrapAlignment.end,
      spacing: 10,
      runSpacing: 8,
      children: [
        if (proposal == null) ...[
          action(w.commonCancel, null, finish),
          action(
            w.notesSuggestChanges,
            Icons.auto_awesome_outlined,
            suggest,
            primary: true,
          ),
        ] else if (!started) ...[
          action(w.notesProposalReject, null, () {
            toast(context, w.notesProposalNothingChanged);
            finish();
          }),
          if (n == 0)
            FilledButton.icon(
              onPressed: null,
              icon: const WpGlyph(Icons.check),
              label: Text(w.notesProposalApply(0, 0)),
            )
          else
            action(
              w.notesProposalApply(n, n),
              Icons.check,
              apply,
              primary: true,
            ),
        ] else ...[
          if (applied.length > 1)
            action(w.notesProposalUndoAll, Icons.undo, () => undo(applied)),
          if (has(ChangeStatus.waiting))
            action(w.commonTryAgain, Icons.refresh, apply),
          action(w.commonDone, null, finish, primary: true),
        ],
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final notes = widget.selection.notes;
    final n = notes.length;
    final result = proposal;
    final phone = displayOf(context).mobile;
    return PopScope(
      canPop: !busy,
      child: Subpage.flowing(
        (w) => w.notesSuggestChanges,
        (context) => Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 940),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(
                    child: SingleChildScrollView(
                      padding: flowInsets(
                        context,
                        const EdgeInsets.symmetric(vertical: 16),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        spacing: 14,
                        children: [
                          Semantics(
                            header: true,
                            child: text(
                              w.notesProposalSelected(
                                w.describe(widget.selection),
                              ),
                              15,
                              bold: true,
                            ),
                          ),
                          for (final note in notes)
                            _Selected(note, widget.visit),
                          Row(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            spacing: 10,
                            children: [
                              const WpGlyph(
                                Icons.verified_user_outlined,
                                size: 18,
                              ),
                              Expanded(
                                child: text(
                                  result == null
                                      ? w.notesDiscloseLocal(n, n)
                                      : w.notesDiscloseLocalMade(n, n),
                                  15,
                                  height: 1.4,
                                  color: muted,
                                ),
                              ),
                            ],
                          ),
                          if (result != null)
                            if (result.changes.isEmpty &&
                                result.rejected.isEmpty)
                              text(w.notesProposalNothing, 17, color: muted)
                            else ...[
                              Wrap(
                                alignment: WrapAlignment.spaceBetween,
                                crossAxisAlignment: WrapCrossAlignment.center,
                                spacing: 12,
                                runSpacing: 8,
                                children: [
                                  Semantics(
                                    header: true,
                                    child: text(
                                      w.notesProposalBy(w.notesLocalProposer),
                                      16,
                                      bold: true,
                                      phone: PhoneText.body,
                                    ),
                                  ),
                                  action(
                                    asText
                                        ? w.notesProposalShowChanges
                                        : w.notesProposalShowText,
                                    Icons.format_quote,
                                    () => setState(() => asText = !asText),
                                  ),
                                ],
                              ),
                              if (status != null)
                                Semantics(
                                  liveRegion: true,
                                  child: text(status!, 15, height: 1.4),
                                ),
                              if (asText)
                                ReadableText(
                                  w.plainProposal(widget.selection, result),
                                  style: type(
                                    onPhone(context, 17, 16),
                                    height: 1.5,
                                    color: Tones.of(context).ink,
                                  ),
                                )
                              else ...[
                                if (!started && result.changes.isNotEmpty)
                                  text(
                                    w.notesProposalUntilApplied,
                                    15,
                                    color: muted,
                                  ),
                                for (final change in result.changes)
                                  ChangeCard(
                                    change,
                                    key: ValueKey(change.key),
                                    included: included.contains(change.key),
                                    busy: busy,
                                    run: runs[change.key],
                                    toggle: busy || started
                                        ? null
                                        : (value) => setState(() {
                                            if (value) {
                                              included.add(change.key);
                                            } else {
                                              included.remove(change.key);
                                            }
                                          }),
                                    resolve: (add) => resolve(change.key, add),
                                    undo: () => undo([runs[change.key]!]),
                                  ),
                              ],
                              if (result.rejected.isNotEmpty) ...[
                                Semantics(
                                  header: true,
                                  child: text(
                                    w.notesProposalNotShown,
                                    15,
                                    bold: true,
                                  ),
                                ),
                                for (final reason in result.rejected)
                                  text(
                                    w.denied(reason),
                                    14,
                                    color: muted,
                                    phone: PhoneText.second,
                                  ),
                              ],
                            ],
                          if (phone) footer(w),
                        ],
                      ),
                    ),
                  ),
                  if (!phone)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 10),
                      child: footer(w),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Selected extends StatelessWidget {
  const _Selected(this.n, this.visit);
  final NoteFacts n;
  final ValueChanged<Json> visit;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final kind = switch (n.category) {
      NoteCategory.highlight => w.notesKindHighlight,
      NoteCategory.note => w.notesKindNote,
      NoteCategory.question => w.notesKindQuestion,
      NoteCategory.quote => w.notesKindQuote,
    };
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(
          onPhone(context, UiCorner.card, 16),
        ),
        color: Tones.of(context).ink.withValues(alpha: .06),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 6,
        children: [
          text(
            [
              if (n.location.isNotEmpty) n.placeIn(context.words),
              kind,
            ].join('  ·  '),
            13,
            color: muted,
          ),
          if (n.prose.isNotEmpty)
            text(
              notePiece(n.prose),
              16,
              lines: 4,
              height: 1.4,
              phone: PhoneText.body,
            ),
          if (n.quote.trim().isNotEmpty)
            text(n.quote, 15, color: muted, book: true, lines: 3, height: 1.4),
          if (n.note['href'] != null)
            action(
              w.notesReadPassage,
              Icons.menu_book_outlined,
              () => visit(n.note),
            ),
        ],
      ),
    );
  }
}
