import 'note.dart';
import 'paper.dart';
import 'references.dart';

/// Deterministic rehearsal. No audio, inference or remote write is initiated.
enum Instruction { heading, question, link, dictate, move }

class Suggestion {
  Suggestion(this.action, this.preview, {this.link});
  final Instruction action;
  final String preview;
  final Note? link;
  bool keep = true;
}

class WritingSession {
  WritingSession(this.page);
  final Note page;
  final turns = <String>[];
  final pending = <Suggestion>[];
  bool active = false, muted = false, dictate = false, expanded = false;
  String? warning;
  int _turn = 0;
  String? _anchor;
  int _before = 0;
  String? _receipt;
  final _originals = <String, String>{};
  bool get reversible => _receipt != null;
  String get subject => page
      .manuscript
      .content
      .parts[_before.clamp(0, page.manuscript.nodes.length - 1)]
      .content;
  void start({bool dictating = false}) {
    active = true;
    muted = false;
    dictate = dictating;
  }

  void stop() {
    active = false;
    muted = false;
    interrupt();
  }

  void interrupt() {
    if (pending.isNotEmpty) turns.add('Interrupted');
    pending.clear();
    warning = null;
  }

  void propose(String prompt, Iterable<Note> library) {
    final request = prompt.trim();
    if (request.isEmpty) return;
    warning = null;
    pending.clear();
    final buffer = page.manuscript;
    final parts = buffer.content.parts;
    _before = buffer.active;
    _anchor = buffer.nodes[_before].id;
    turns.add(request);
    if (dictate) {
      pending.add(Suggestion(Instruction.dictate, request));
      return;
    }
    final words = request.toLowerCase();
    final value = request.contains(':')
        ? request.split(':').skip(1).join(':').trim()
        : '';
    if (words.contains('link')) {
      final target = library
          .where(
            (n) =>
                n != page &&
                n.title.text.isNotEmpty &&
                words.contains(n.name.toLowerCase()),
          )
          .firstOrNull;
      if (target != null) {
        pending.add(Suggestion(Instruction.link, target.name, link: target));
      } else {
        warning = 'Choose the note you want to link.';
      }
    }
    if (words.contains('heading') || words.contains('section')) {
      pending.add(
        Suggestion(Instruction.heading, value.isNotEmpty ? value : page.name),
      );
    }
    if (words.contains('question')) {
      final term = page.tags.firstOrNull ?? page.name;
      pending.add(
        Suggestion(
          Instruction.question,
          'What evidence supports the idea about “$term”?',
        ),
      );
    }
    if (words.contains('move down')) {
      if (_before + 1 < parts.length) {
        pending.add(
          Suggestion(Instruction.move, 'Move block ${_before + 1} down'),
        );
      } else {
        warning = 'Choose a block above the last one.';
      }
    }
    if (pending.isEmpty && warning == null) {
      warning =
          'Try a section, question, note link or dictation in this preview.';
    }
  }

  void apply() {
    final changes = pending.where((s) => s.keep).toList();
    if (changes.isEmpty) return;
    final buffer = page.manuscript;
    final index = buffer.nodes.indexWhere((n) => n.id == _anchor);
    if (index < 0) {
      warning =
          'The original block changed. Select it again and repeat the instruction.';
      return;
    }
    final before = buffer.content.parts.toList();
    page.checkpoint();
    final receipt = '${page.id}-${++_turn}';
    if (changes.any((s) => s.action == Instruction.move)) {
      if (index + 1 >= before.length || changes.length != 1) {
        warning = 'Review a move separately.';
        return;
      }
      _receipt = null;
      buffer.move(index, 1);
    } else {
      _receipt = receipt;
      _originals.clear();
      final changesAfter = <Piece>[];
      final changesBefore = <Piece>[];
      for (final change in changes) {
        final item = switch (change.action) {
          Instruction.link => backlink(change.link!),
          Instruction.heading => Piece(
            BlockKind.heading,
            content: change.preview,
            meta: {'level': 2},
          ),
          Instruction.question => Piece(
            BlockKind.prompt,
            content: change.preview,
          ),
          _ => Piece(BlockKind.paragraph, content: change.preview),
        };
        final tag = '$receipt-${_originals.length}';
        final piece = Piece(
          item.kind,
          content: item.content,
          meta: {...item.meta, 'proposal': tag},
        );
        _originals[tag] = Paper([piece]).encode();
        (change.action == Instruction.heading ? changesBefore : changesAfter)
            .add(piece);
      }
      buffer.surround(index, changesBefore, changesAfter);
    }
    page.checkpoint();
    warning = null;
    turns.add(
      'Applied ${changes.length} ${changes.length == 1 ? "change" : "changes"}',
    );
    pending.clear();
  }

  void undo() {
    final parts = page.manuscript.content.parts;
    final indexes = <int>[];
    for (final (i, block) in parts.indexed) {
      final tag = block.meta['proposal'];
      if (!_originals.containsKey(tag)) continue;
      if (_originals[tag] != Paper([block]).encode()) {
        warning = 'Your wording has changed. This block was kept.';
        return;
      }
      indexes.add(i);
    }
    if (indexes.length != _originals.length) {
      warning =
          'Some changes were edited or removed. Review the current draft.';
      return;
    }
    page.checkpoint();
    page.manuscript.removeSet(indexes);
    page.checkpoint();
    _receipt = null;
    warning = null;
    turns.add('Undid the suggested edit. Your writing is unchanged.');
  }
}
