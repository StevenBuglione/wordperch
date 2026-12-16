import 'dart:convert';
import 'package:flutter/material.dart';

enum OutputFormat {
  markdown('Markdown'),
  csv('CSV'),
  json('JSON');

  const OutputFormat(this.label);
  final String label;
}

typedef Draft = ({String title, String text});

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
  final int book, chapter;
  final String source;
  bool comparison = false;
  bool favorite = false, dismissed = false, synced = false;
  late Draft _snapshot;
  final _revisions = <Draft>[];
  Draft get current => (title: title.text, text: body.text);
  Draft? get previous => _revisions.lastOrNull;
  void _dirty() {
    if (current != _snapshot) synced = false;
  }

  void checkpoint() {
    if (current == _snapshot) return;
    _revisions.add(_snapshot);
    _snapshot = current;
  }

  void revise(String text, {String? name}) {
    checkpoint();
    if (name != null) title.text = name;
    body.text = text;
    checkpoint();
  }

  void restore() {
    final old = previous;
    if (old != null) revise(old.text, name: old.title);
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
    title.dispose();
    body.dispose();
  }
}
