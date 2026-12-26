import '../../../data/note_changes.dart';
import '../../../domain/proposal/local.dart';
import '../../../domain/proposal/validation.dart';
import '../../i18n/language.dart';
import '../placed.dart';

extension ProposalWords on ReaderStrings {
  String partName(String name) => switch (name) {
    'Link' => notesPartLink,
    'Title' => notesPartTitle,
    'Tag' => notesPartTag,
    'Summary' => notesPartSummary,
    'Flashcard' => notesPartFlashcard,
    'Layout' => notesPartLayout,
    _ => name,
  };
  String label(ProposalBlock block) => switch (block) {
    ProposalBlock.link => notesBlockLink,
    ProposalBlock.title => notesBlockTitle,
    ProposalBlock.tag => notesBlockTag,
    ProposalBlock.summary => notesBlockSummary,
    ProposalBlock.flashcard => notesBlockFlashcard,
  };
  String denied(Rejection part) {
    final reason = switch (part.reason) {
      InvalidPart.unreadable => notesRejectUnreadable,
      InvalidPart.unknown => notesRejectUnknown,
      InvalidPart.unselected => notesRejectUnselected,
      InvalidPart.citesUnselected => notesRejectCitesUnselected,
      InvalidPart.saved => notesRejectSaved,
      InvalidPart.titleShape => notesRejectTitleShape,
      InvalidPart.hasTitle => notesRejectHasTitle,
      InvalidPart.tagShape => notesRejectTagShape(part.argument),
      InvalidPart.linksUnselected => notesRejectLinksUnselected,
      InvalidPart.selfLink => notesRejectSelfLink,
      InvalidPart.shareTag => notesRejectShareTag(part.argument),
      InvalidPart.hasTag => notesRejectHasTag(part.argument),
      InvalidPart.noPassage => notesRejectNoPassage,
      InvalidPart.noSources => notesRejectNoSources,
      InvalidPart.summaryLength => notesRejectSummaryLength,
      InvalidPart.cardLength => notesRejectCardLength,
      InvalidPart.answer => notesRejectAnswer,
      InvalidPart.repeat => notesRejectRepeat,
    };
    return notesProposalRejectedLine(partName(part.kind), reason);
  }

  String status(ChangeStatus status) => switch (status) {
    ChangeStatus.chosen => notesProposalIncluded,
    ChangeStatus.applied => notesStatusApplied,
    ChangeStatus.conflict => notesStatusConflict,
    ChangeStatus.waiting => notesStatusWaiting,
    ChangeStatus.refused => notesStatusRefused,
    ChangeStatus.undone => notesStatusUndone,
    ChangeStatus.kept => notesStatusKept,
  };
  String notice(ChangeMessage message) => switch (message) {
    ChangeMessage.deleted => notesApplyDeleted,
    ChangeMessage.anchorDeleted => notesApplyAnchorDeleted,
    ChangeMessage.offline => notesApplyOffline,
    ChangeMessage.refused => notesApplyRefused,
    ChangeMessage.undoBlocked => notesUndoBlocked,
    ChangeMessage.undoNewChanged => notesUndoNewChanged,
    ChangeMessage.undoOffline => notesUndoOffline,
    ChangeMessage.undoRefused => notesUndoRefused,
  };
  String describe(NoteSelection selected) {
    final count = selected.notes.length;
    final books = selected.notes
        .map((n) => n.book)
        .where((s) => s.isNotEmpty)
        .toSet();
    final chapters =
        selected.notes
            .map(
              (n) => int.tryParse(
                n.location.replaceFirst(RegExp('^Chapter '), ''),
              ),
            )
            .nonNulls
            .toSet()
            .toList()
          ..sort();
    return [
      notesSelectionNotes(count, count),
      if (books.isNotEmpty)
        books.length == 1
            ? books.first
            : notesSelectionBooks(books.length, books.length),
      if (chapters.length == 1)
        notesChapter(chapters.first)
      else if (chapters.length == 2)
        notesSelectionChaptersTwo(chapters.first, chapters.last)
      else if (chapters.isNotEmpty)
        notesSelectionChaptersMany(
          chapters.take(chapters.length - 1).join(', '),
          chapters.last,
        ),
    ].join('  ·  ');
  }

  String plain(ProposedChange change) {
    final first = clip(change.targets.first.headline);
    return switch (change.block) {
      ProposalBlock.link => notesChangeLink(
        first,
        clip(change.targets.last.headline),
        change.value,
      ),
      ProposalBlock.tag => notesChangeTag(first, change.value),
      ProposalBlock.title => notesChangeTitle(first, change.value),
      ProposalBlock.summary => notesChangeSummary(first, change.value),
      ProposalBlock.flashcard => notesChangeFlashcard(
        change.value,
        change.answer,
      ),
    };
  }

  String plainProposal(NoteSelection selection, CheckedProposal result) {
    final count = selection.notes.length;
    return [
      notesProposalTextTitle(describe(selection)),
      notesDiscloseLocalMade(count, count),
      '',
      notesProposalTextSelected,
      for (final n in selection.notes)
        '- ${clip(n.headline, 120)}${n.location.isEmpty ? "" : " (${n.placeIn(this)})"}',
      if (result.changes.isNotEmpty) ...[
        '',
        notesProposalTextChanges,
        for (final (i, c) in result.changes.indexed) '${i + 1}. ${plain(c)}',
      ],
      if (result.rejected.isNotEmpty) ...[
        '',
        notesProposalTextNotShown,
        for (final rejected in result.rejected) '- ${denied(rejected)}',
      ],
    ].join('\n');
  }
}
