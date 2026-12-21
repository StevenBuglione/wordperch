import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:material_ui/material_ui.dart';

import '../../../ui/editor/manuscript.dart';
import '../../../ui/editor/paper.dart';

enum OutputFormat {
  markdown('Markdown'),
  csv('CSV'),
  json('JSON');

  const OutputFormat(this.label);
  final String label;
}

typedef Draft = ({String title, String text, String document});

typedef DraftPassage = ({int book, int chapter, String words});

class Note {
  Note(
    String name,
    String content, [
    this.book = 0,
    this.chapter = 6,
    this.source = '',
  ]) : title = TextEditingController(text: name),
       body = TextEditingController(text: content) {
    body.addListener(_dirty);
    title.addListener(_dirty);
    _snapshot = current;
  }
  final TextEditingController title, body;
  Paper? _initial;
  void seed(Paper paper) {
    assert(_manuscript == null);
    _initial = paper;
    body.text = paper.plain;
    _snapshot = current;
  }

  Manuscript? _manuscript;
  Manuscript get manuscript {
    if (_manuscript == null) {
      _manuscript = Manuscript(body, initial: _initial)..addListener(_dirty);
      _initial = null;
    }
    return _manuscript!;
  }

  String get document =>
      (_manuscript?.content ?? _initial ?? Paper.text(body.text)).encode();
  static int _next = 0;
  final String id = 'draft-${_next++}';
  final tags = <String>{};
  final links = <Note>{};
  Iterable<String> get references sync* {
    for (final block in _manuscript?.content.parts ?? const <Piece>[]) {
      if (block.kind == BlockKind.link) yield block.meta['id'] as String;
      if (block.kind == BlockKind.research) {
        for (final item
            in (block.meta['sources'] as List).cast<Map<String, dynamic>>()) {
          yield item['id'] as String;
        }
      }
    }
  }

  Set<Note> related(Iterable<Note> notes) {
    final ids = references.toSet();
    return {
      ...links,
      for (final other in notes)
        if (other != this &&
            (ids.contains(other.id) ||
                other.links.contains(this) ||
                other.references.contains(id)))
          other,
    };
  }

  String folder = '', device = 'Phone';
  bool inbox = false;
  String get name => title.text.trim().isEmpty ? 'Untitled' : title.text.trim();
  final int book, chapter;
  final String source;
  final _pins = ValueNotifier<List<DraftPassage>>(const []);
  ValueListenable<List<DraftPassage>> get pins => _pins;
  void pin(DraftPassage passage) {
    if (_pins.value.length == 2 ||
        _pins.value.contains(passage) ||
        passage.words.trim().isEmpty) {
      return;
    }
    _pins.value = List.unmodifiable([..._pins.value, passage]);
  }

  void unpin(DraftPassage passage) {
    _pins.value = List.unmodifiable(_pins.value.where((p) => p != passage));
  }

  bool comparison = false;
  bool favorite = false, dismissed = false, synced = false;
  late Draft _snapshot;
  final _revisions = <Draft>[];
  Draft get current => (title: title.text, text: body.text, document: document);
  Draft? get previous => _revisions.lastOrNull;
  void _dirty() {
    if (synced && current != _snapshot) synced = false;
  }

  void checkpoint() {
    if (current == _snapshot) return;
    _revisions.add(_snapshot);
    _snapshot = current;
  }

  void revise(String text, {String? name}) {
    checkpoint();
    if (name != null) title.text = name;
    if (_initial != null) {
      manuscript.projection.text = text;
    } else {
      body.text = text;
    }
    checkpoint();
  }

  void restore() {
    final old = previous;
    if (old == null) return;
    checkpoint();
    title.text = old.title;
    unawaited(manuscript.replace(Paper.decode(old.document)));
    checkpoint();
  }

  String proposal({bool conflict = false}) {
    const initial = 'Trust is what you do when nobody asks.';
    final value = body.text;
    if (conflict) {
      return previous?.text ??
          (value == initial
              ? 'Jory’s watch was over, yet he chose to wait for Mara.'
              : '$value — revisit this passage.');
    }
    final range = body.selection;
    if (range.isValid && !range.isCollapsed) {
      final piece = range
          .textInside(value)
          .trim()
          .replaceAll(RegExp(r'\s+'), ' ');
      return value.replaceRange(range.start, range.end, _sentence(piece));
    }
    if (value == initial || value.trim().isEmpty && book == 0) {
      return 'Jory stayed past his watch without being asked. I read that choice as a sign of trust.';
    }
    return _sentence(value.trim().replaceAll(RegExp(r'[ \t]+'), ' '));
  }

  static String _sentence(String text) {
    if (text.isEmpty) return '';
    final upper =
        text.characters.first.toUpperCase() +
        text.characters.skip(1).toString();
    return '.!?'.contains(text.characters.last) ? upper : '$upper.';
  }

  String export(
    String bookTitle,
    OutputFormat format, {
    required bool includeNotes,
  }) {
    final fields = [bookTitle, source, if (includeNotes) body.text];
    return switch (format) {
      OutputFormat.json => jsonEncode(fields),
      OutputFormat.csv =>
        fields.map((f) => '"${f.replaceAll('"', '""')}"').join(','),
      OutputFormat.markdown =>
        '---\nchapter: $chapter\n---\n# $bookTitle\n> ${source.replaceAll("\n", "\n> ")}\n${includeNotes ? body.text : ""}',
    };
  }

  void dispose() {
    _pins.dispose();
    _manuscript?.dispose();
    title.dispose();
    body.dispose();
  }
}
