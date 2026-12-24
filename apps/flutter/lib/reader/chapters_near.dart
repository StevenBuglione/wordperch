import 'dart:async';

import '../data/api.dart';
import 'chapter_style.dart';
import 'reading_session.dart';

typedef NearChapter = (String, ChapterStyle?);

class ChaptersNear {
  ChaptersNear(this.r);
  final ReadingSession r;
  final _near = <int, Future<NearChapter>>{};

  Future<NearChapter> peek(int chapter) {
    final kept = _near.remove(chapter) ?? _peek(chapter);
    _near[chapter] = kept;
    if (_near.length > 3) {
      final oldest = _near.keys.first;
      _near.removeWhere((key, _) => key == oldest);
    }
    unawaited(_forgetFailed(chapter, kept));
    return kept;
  }

  Future<void> _forgetFailed(int chapter, Future<NearChapter> kept) async {
    try {
      await kept;
    } on Object {
      if (_near[chapter] == kept) _near.removeWhere((key, _) => key == chapter);
    }
  }

  Future<NearChapter> _peek(int chapter) async {
    final edition = r.edition, editions = r.editions;
    final anchor = edition.chapters[chapter], current = r.book;
    final local = current == null || editions.saved != null
        ? null
        : await r.downloads?.localText(current, edition, anchor);
    final source = local ?? await editions.chapter(edition, anchor);
    List<Json> marks;
    try {
      marks = await editions.markup(edition.id, anchor);
    } on ApiFailure catch (e) {
      if (!e.unavailable) return (source, null);
      final copy = await r.downloads?.cached(r.bookId, edition: edition.id);
      marks = copy?.marks(anchor) ?? [];
    }
    return (
      source,
      ChapterStyle(source, marks, annotations: r.annotations, href: anchor),
    );
  }

  Future<List<Json>?> marks(String anchor) async {
    final id = r.edition.id;
    try {
      return await r.editions.markup(id, anchor);
    } on ApiFailure catch (e) {
      if (e.signedOut) return null;
      if (!e.unavailable) return const [];
      final copy = await r.downloads?.cached(r.bookId, edition: id);
      return copy?.marks(anchor) ?? const [];
    }
  }
}
