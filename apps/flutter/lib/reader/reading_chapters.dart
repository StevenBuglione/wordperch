import 'dart:async';

import '../data/api.dart';
import '../data/catalog.dart';
import '../domain/printed_chapters.dart';
import 'reading_session.dart';

class ReadingChapters {
  ReadingChapters(this.r, this.changed);
  final ReadingSession r;
  final void Function() changed;
  List<Json> _sections = [], _contents = [];
  List<Json>? _told;
  PrintedChapters? _printed;
  bool _looked = false;

  List<Json> get sections => _sections;
  set sections(List<Json> value) {
    _sections = value;
    _looked = false;
  }

  List<Json> get contents => _contents;
  set contents(List<Json> value) {
    _contents = value;
    _looked = false;
  }

  List<Json>? get told => _told;
  set told(List<Json>? value) {
    _told = value;
    _looked = false;
  }

  PrintedChapters? get printed {
    if (_looked) return _printed;
    _looked = true;
    return _printed = PrintedChapters.of(
      contents: _contents,
      sections: _sections,
      files: r.edition.chapters,
      told: _told,
    );
  }

  final completed = <String>{};
  final _completing = <String>{};

  int? number(String at) =>
      sections.where((s) => s['href'] == at).firstOrNull?['chapter'] as int?;

  Future<void> complete(String mode, {bool automatic = false}) async {
    final at = r.href, journal = r.journal;
    if (r.closed ||
        r.editions.saved != null ||
        number(at) == null ||
        completed.contains(at) ||
        !_completing.add(at)) {
      return;
    }
    try {
      for (var attempt = 0; attempt < 10; attempt++) {
        if (await journal.flush(at)) break;
        if (r.closed || journal.conflicted) return;
        await Future<void>.delayed(const Duration(milliseconds: 1500));
      }
      if (r.closed || journal.conflicted) return;
      final result = await journal.progress.complete(
        at,
        r.editions.api.isDisplay ? 'tv' : mode,
      );
      if (r.closed) return;
      completed.addAll(result);
      changed();
    } on ApiFailure {
      if (!automatic) rethrow;
    } finally {
      _completing.remove(at);
    }
  }

  Future<Json?> read() async {
    try {
      final copy = r.editions.saved;
      final details = copy == null
          ? await Catalog(r.editions.api).details(r.bookId)
          : copy.data['detail'] as Json?;
      if (r.closed || details == null) return details;
      sections = (details['sections'] as List? ?? []).cast<Json>();
      contents = (details['contents'] as List? ?? []).cast<Json>();
      told = (details['printedChapters'] as List?)?.cast<Json>();
      completed.addAll(
        sections
            .where((e) => e['completed'] == true)
            .map((e) => e['href'] as String),
      );
      changed();
      return details;
    } on ApiFailure catch (_) {
      return null;
    }
  }
}
