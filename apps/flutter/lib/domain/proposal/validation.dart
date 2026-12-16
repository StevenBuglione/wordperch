import 'package:collection/collection.dart';
import '../note_facts.dart';
import '../study_entry.dart';
import 'local.dart';

enum ProposalBlock {
  link('Link'),
  title('Title'),
  tag('Tag'),
  summary('Summary'),
  flashcard('Flashcard');

  const ProposalBlock(this.id);
  final String id;
}

enum InvalidPart {
  unreadable,
  unknown,
  unselected,
  citesUnselected,
  saved,
  titleShape,
  hasTitle,
  tagShape,
  linksUnselected,
  selfLink,
  shareTag,
  hasTag,
  noPassage,
  noSources,
  summaryLength,
  cardLength,
  answer,
  repeat,
}

typedef Rejection = ({String kind, InvalidPart reason, String? argument});
typedef NoteEdit = ({NoteFacts original, String after});
typedef CheckedProposal = ({
  List<ProposedChange> changes,
  List<Rejection> rejected,
});

class ProposedChange {
  const ProposedChange(
    this.key,
    this.block,
    this.value,
    this.targets,
    this.sources, {
    this.edits = const [],
    this.body,
    this.answer,
  });
  final String key, value;
  final ProposalBlock block;
  final List<NoteEdit> edits;
  final List<NoteFacts> targets, sources;
  final String? body, answer;
  NoteFacts? get anchor => body == null ? null : targets.first;
}

final _tag = RegExp(r'^\p{L}[\p{L}\p{N}_-]{0,39}$', unicode: true);
String? cleanTag(String value) {
  final tag = value.trim().replaceFirst(RegExp('^#'), '').toLowerCase();
  return _tag.hasMatch(tag) && !studyMarkers.contains(tag) ? tag : null;
}

String withChange(ProposalBlock block, String value, String body) {
  if (block == ProposalBlock.title) {
    return body.trim().isEmpty ? value : '$value\n\n$body';
  }
  if (block == ProposalBlock.tag || block == ProposalBlock.link) {
    if (noteTags(body).contains(value)) return body;
    return '${body.trimRight()}${body.trim().isEmpty ? "" : " "}#$value';
  }
  return body;
}

/// Accept only the bounded Stack of zero-argument blocks that Kotlin accepts.
/// No layout text or identifiers are ever evaluated as expressions.
List<String>? proposalLayout(String source) {
  if (source.length > 240) return null;
  final match = RegExp(
    r'^root\s*=\s*Stack\(\[\s*([A-Za-z]+\(\)(?:\s*,\s*[A-Za-z]+\(\)){0,5})\s*\]\)$',
  ).firstMatch(source.trim());
  if (match == null) return null;
  return RegExp('[A-Za-z]+').allMatches(match[1]!).map((m) => m[0]!).toList();
}

CheckedProposal checkProposal(ProposalDraft draft, NoteSelection selection) {
  final changes = <ProposedChange>[];
  final rejected = <Rejection>[];
  final seen = <String>{};
  final result = (changes: changes, rejected: rejected);
  if (draft.layout.trim().isEmpty && draft.parts.isEmpty) return result;
  final names = proposalLayout(draft.layout);
  if (names == null || names.length != draft.parts.length) {
    for (final part
        in draft.parts.isEmpty
            ? [const ProposalPart('Layout', '')]
            : draft.parts) {
      rejected.add((
        kind: part.kind,
        reason: InvalidPart.unreadable,
        argument: null,
      ));
    }
    return result;
  }
  for (final (i, name) in names.indexed) {
    final part = draft.parts[i];
    void reject(InvalidPart reason, [String? argument]) =>
        rejected.add((kind: name, reason: reason, argument: argument));
    final block = ProposalBlock.values.firstWhereOrNull((b) => b.id == name);
    if (block == null || part.kind != name) {
      reject(InvalidPart.unknown);
      continue;
    }
    final note = selection.byId[part.note];
    if (note == null) {
      reject(InvalidPart.unselected);
      continue;
    }
    final ids = part.sources.toSet();
    final sources = ids.map((id) => selection.byId[id]).nonNulls.toList();
    if (sources.length != ids.length) {
      reject(InvalidPart.citesUnselected);
      continue;
    }
    final key = 'p$i', text = part.text.trim();
    ProposedChange change;
    switch (block) {
      case ProposalBlock.title:
        if (marked(note)) {
          reject(InvalidPart.saved);
          continue;
        }
        if (text.length < 2 ||
            text.length > 80 ||
            text.contains('\n') ||
            text.contains('#')) {
          reject(InvalidPart.titleShape);
          continue;
        }
        if (note.body.trimLeft().startsWith(text)) {
          reject(InvalidPart.hasTitle);
          continue;
        }
        change = ProposedChange(
          key,
          block,
          text,
          [note],
          sources,
          edits: [(original: note, after: withChange(block, text, note.body))],
        );
      case ProposalBlock.tag:
      case ProposalBlock.link:
        final tag = cleanTag(text);
        if (tag == null) {
          reject(InvalidPart.tagShape, clip(text, 30));
          continue;
        }
        final targets = [note];
        if (block == ProposalBlock.link) {
          final other = selection.byId[part.other];
          if (other == null) {
            reject(InvalidPart.linksUnselected);
            continue;
          }
          if (other.id == note.id) {
            reject(InvalidPart.selfLink);
            continue;
          }
          targets.add(other);
        }
        if (targets.any(marked)) {
          reject(InvalidPart.saved);
          continue;
        }
        final edits = [
          for (final n in targets)
            if (!n.tags.contains(tag))
              (original: n, after: withChange(block, tag, n.body)),
        ];
        if (edits.isEmpty) {
          reject(
            block == ProposalBlock.link
                ? InvalidPart.shareTag
                : InvalidPart.hasTag,
            tag,
          );
          continue;
        }
        change = ProposedChange(
          key,
          block,
          tag,
          targets,
          sources.isEmpty ? targets : sources,
          edits: edits,
        );
      case ProposalBlock.summary:
      case ProposalBlock.flashcard:
        if (note.passage == null) {
          reject(InvalidPart.noPassage);
          continue;
        }
        if (sources.isEmpty) {
          reject(InvalidPart.noSources);
          continue;
        }
        if (block == ProposalBlock.summary) {
          if (text.length < 12 || text.length > 600) {
            reject(InvalidPart.summaryLength);
            continue;
          }
          change = ProposedChange(
            key,
            block,
            text,
            [note],
            sources,
            body: '$text #summary',
          );
        } else {
          final answer = part.answer?.trim() ?? '';
          if (text.length < 3 ||
              text.length > 300 ||
              answer.isEmpty ||
              answer.length > 300) {
            reject(InvalidPart.cardLength);
            continue;
          }
          final exact = normal(answer);
          if (exact.isEmpty ||
              !sources.any(
                (n) =>
                    normal(n.prose).contains(exact) ||
                    normal(n.quote).contains(exact),
              )) {
            reject(InvalidPart.answer);
            continue;
          }
          change = ProposedChange(
            key,
            block,
            text,
            [note],
            sources,
            answer: answer,
            body: StudyEntry(EntryFormat.flashcard, text, back: answer).body,
          );
        }
    }
    if (!seen.add(
      '$block|${change.edits.map((v) => v.original.id).toList()}|${change.anchor?.id}|${normal(change.value)}',
    )) {
      reject(InvalidPart.repeat);
      continue;
    }
    changes.add(change);
  }
  return result;
}
