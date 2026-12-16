import 'dart:convert';
import 'dart:typed_data';

import '../domain/study_page.dart';
import 'api.dart';

/// Each line replaces the entire page. A terminal snapshot ends the read,
/// even if the HTTP connection has yet to close.
class StudyFrames {
  StudyFrames(this.preview);
  final void Function(StudyPage)? preview;
  final _line = BytesBuilder(copy: false);
  StudyPage? _result;
  bool add(List<int> chunk) {
    if (_result != null) return true;
    var start = 0;
    while (start < chunk.length) {
      final newline = chunk.indexOf(10, start);
      final end = newline < 0 ? chunk.length : newline;
      if (_line.length + end - start > 256 * 1024) {
        throw const ApiFailure(422, 'study_unchecked');
      }
      _line.add(chunk.sublist(start, end));
      if (newline < 0) return false;
      _emit();
      if (_result != null) return true;
      start = end + 1;
    }
    return false;
  }

  void _emit() {
    try {
      final text = utf8.decode(_line.takeBytes());
      if (text.trim().isEmpty) return;
      final data = jsonDecode(text);
      if (data is Json) {
        final page = StudyPage.read(data);
        if (!page.preparing) {
          _result = page;
        } else if (page.sources.isNotEmpty) {
          preview?.call(page);
        }
        return;
      }
    } on FormatException {
      // Neither malformed UTF-8 nor invalid JSON is a lost connection.
    }
    throw const ApiFailure(422, 'study_unchecked');
  }

  StudyPage finish() {
    if (_result == null && _line.isNotEmpty) _emit();
    return _result ?? (throw const ApiFailure(0, 'incomplete_study'));
  }
}
