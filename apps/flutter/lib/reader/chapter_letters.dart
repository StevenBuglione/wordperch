import 'dart:async';

import '../data/api.dart';
import '../data/late_letters.dart';
import 'chapter_style.dart';

class ChapterLetters {
  ChapterLetters({required this.family, required this.changed}) {
    _late?.addListener(changed);
  }

  static const patience = Duration(milliseconds: 500);

  final String? Function() family;
  final void Function() changed;
  final LateLetters? _late = LateLetters.here;
  void Function()? _kept;
  bool _closed = false;

  bool get arrived {
    final needed = family();
    return needed == null || (_late?.has(needed) ?? true);
  }

  Future<List<Json>?> styled(Future<List<Json>?> marking) async {
    final over = Stopwatch()..start();
    try {
      final marks = await marking.timeout(patience, onTimeout: () => null);
      if (marks != null) await before(marks, within: patience - over.elapsed);
      return marks;
    } on Object {
      return null;
    }
  }

  Future<void> before(List<Json> marks, {Duration within = patience}) async {
    final needed = family();
    if (arrived || needed == null || !marks.any(ChapterStyle.leans)) return;
    await _late?.before(needed, within: within);
  }

  void show({required bool leans}) {
    if (leans && !arrived && !_closed) {
      _kept ??= _late?.keep();
    } else {
      _kept?.call();
      _kept = null;
    }
  }

  void dispose() {
    _closed = true;
    show(leans: false);
    _late?.removeListener(changed);
  }
}
