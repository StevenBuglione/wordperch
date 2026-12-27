import 'package:material_ui/material_ui.dart';

import '../../../data/note_changes.dart';
import '../../../domain/proposal/local.dart';
import '../../../domain/proposal/validation.dart';
import '../../../domain/study_entry.dart';
import '../../../kit.dart';
import '../../../ui/adaptive.dart';
import '../../i18n/language.dart';
import '../placed.dart';
import 'words.dart';

class ChangeCard extends StatelessWidget {
  const ChangeCard(
    this.change, {
    required this.included,
    required this.toggle,
    required this.run,
    required this.undo,
    required this.resolve,
    required this.busy,
    super.key,
  });
  final ProposedChange change;
  final ChangeRun? run;
  final ValueChanged<bool>? toggle;
  final bool included, busy;
  final VoidCallback undo;
  final ValueChanged<bool> resolve;
  @override
  Widget build(BuildContext context) {
    final w = context.words, t = Tones.of(context);
    final active = run;
    final anchor = change.anchor;
    final title = w.label(change.block);
    return Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(
        color: t.ink.withValues(alpha: included ? .1 : .055),
        borderRadius: BorderRadius.circular(22),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 14,
        children: [
          if (active == null)
            Material(
              type: MaterialType.transparency,
              child: SwitchListTile.adaptive(
                contentPadding: EdgeInsets.zero,
                value: included,
                onChanged: toggle,
                title: text(title, 16, bold: true, phone: PhoneText.body),
                subtitle: text(w.plain(change), 13, color: muted, lines: 3),
              ),
            )
          else
            Row(
              spacing: 10,
              children: [
                Expanded(
                  child: text(title, 16, bold: true, phone: PhoneText.body),
                ),
                Flexible(
                  child: Semantics(
                    liveRegion: true,
                    child: text(
                      w.status(active.status),
                      14,
                      color: muted,
                      phone: PhoneText.second,
                    ),
                  ),
                ),
              ],
            ),
          for (final edit in active?.edits ?? change.edits)
            _Compare(edit, change),
          if (anchor != null) ...[
            text(
              w.notesProposalNewNote(prefix(anchor.brief, 60)),
              13,
              color: muted,
            ),
            if (change.answer != null) ...[
              text(
                w.notesProposalQuestion(change.value),
                16,
                height: 1.4,
                phone: PhoneText.body,
              ),
              text(
                w.notesProposalAnswer(change.answer),
                16,
                height: 1.4,
                phone: PhoneText.body,
              ),
            ] else
              text(change.value, 16, height: 1.4, phone: PhoneText.body),
          ],
          if (change.sources.isNotEmpty)
            text(
              w.notesProposalFrom(
                change.sources
                    .map((n) => n.location.isEmpty ? n.book : n.placeIn(w))
                    .join(', '),
              ),
              13,
              color: muted,
            ),
          if (active?.message case final ChangeMessage message)
            Semantics(
              liveRegion: true,
              child: text(w.notice(message), 14, phone: PhoneText.second),
            ),
          if (active?.conflict case final now?) ...[
            Semantics(
              header: true,
              child: text(w.notesProposalConflictTitle, 15, bold: true),
            ),
            text(w.notesProposalNow, 13, color: muted),
            text(
              now.body.isEmpty ? w.notesHighlightOnly : noteText(now.body),
              16,
              height: 1.4,
              phone: PhoneText.body,
            ),
            text(w.notesProposalWithChange, 13, color: muted),
            MarkedText(noteText(active!.rebased!), change),
            if (!busy)
              Wrap(
                spacing: 10,
                runSpacing: 10,
                children: [
                  action(
                    w.notesProposalAddNewer,
                    null,
                    () => resolve(true),
                    primary: true,
                  ),
                  action(w.notesProposalKeep, null, () => resolve(false)),
                ],
              ),
          ],
          if (!busy && active?.canUndo == true)
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: action(w.notesProposalUndo, Icons.undo, undo),
            ),
        ],
      ),
    );
  }
}

class _Compare extends StatelessWidget {
  const _Compare(this.edit, this.change);
  final NoteEdit edit;
  final ProposedChange change;
  @override
  Widget build(BuildContext context) {
    final w = context.words, n = edit.original;
    final before = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 6,
      children: [
        text(
          n.location.isEmpty
              ? w.notesBefore
              : w.notesProposalBeforeAt(n.placeIn(w)),
          13,
          color: muted,
        ),
        text(
          n.body.trim().isEmpty ? w.notesHighlightOnly : noteText(n.body),
          16,
          color: muted,
          lines: 6,
          height: 1.4,
          phone: PhoneText.second,
        ),
      ],
    );
    final after = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 6,
      children: [
        text(w.notesAfter, 13, color: muted),
        MarkedText(noteText(edit.after), change),
      ],
    );
    return LayoutBuilder(
      builder: (_, box) => box.maxWidth >= 520
          ? Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 24,
              children: [
                Expanded(child: before),
                Expanded(child: after),
              ],
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 8,
              children: [before, after],
            ),
    );
  }
}

class MarkedText extends StatelessWidget {
  const MarkedText(this.body, this.change, {super.key});
  final String body;
  final ProposedChange change;
  @override
  Widget build(BuildContext context) {
    final t = Tones.of(context);
    final value = change.block == ProposalBlock.title
        ? change.value
        : '#${change.value}';
    final start = change.block == ProposalBlock.title
        ? 0
        : body.lastIndexOf(value);
    if (start < 0 || !body.startsWith(value, start)) {
      return text(body, 16, height: 1.4, phone: PhoneText.body);
    }
    return Text.rich(
      TextSpan(
        style: type(onPhone(context, 17, 16), height: 1.4, color: t.ink),
        children: [
          TextSpan(text: body.substring(0, start)),
          TextSpan(
            text: value,
            style: TextStyle(backgroundColor: t.ink.withValues(alpha: .16)),
          ),
          TextSpan(text: body.substring(start + value.length)),
        ],
      ),
    );
  }
}
