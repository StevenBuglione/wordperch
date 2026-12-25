import '../../../data/catalog.dart';
import '../../../data/edition.dart';
import '../../../data/progress.dart';
import '../../../domain/sentences.dart';
import '../../library_session.dart';

typedef Said = ({String? before, String line});

Future<Said?> whereTheyStopped(LibrarySession session, CatalogBook book) async {
  if (session.offline || book.loan != null) return null;
  try {
    final editions = Editions(session.api);
    final edition = await editions.prepare(book.id);
    if (edition.layout == 'comic' || edition.layout == 'pdf-scan') return null;
    final place = await Progress(
      session.api,
      edition.id,
      session.reader.id,
    ).current();
    if (place != null && edition.chapters.contains(place.href)) {
      final text = await editions.chapter(edition, place.href);
      if (place.offset > 0) return sentenceAt(text, place.offset);
      if (text.length >= _tale) return sentenceAt(text, _start(text));
    }
    if (book.percent > 1) return null;
    for (final chapter in edition.chapters.take(6)) {
      final text = await editions.chapter(edition, chapter);
      if (text.length >= _tale) return sentenceAt(text, _start(text));
    }
    return null;
  } on Object {
    return null;
  }
}

const _tale = 6000;

int _start(String text) {
  for (final line in RegExp('[^\\n]+').allMatches(text)) {
    if (line.end - line.start >= 60) return line.start;
  }
  return 0;
}

String _spoken(String sentence) {
  final last = sentence.trim().split(RegExp(r'\n\s*\n')).last;
  return (last.length < 12 ? sentence : last)
      .replaceAll(RegExp(r'\s+'), ' ')
      .trim();
}

Said? sentenceAt(String source, int offset) {
  final from = (offset - 400).clamp(0, source.length);
  final near = source.substring(from, (offset + 600).clamp(0, source.length));
  String? before;
  var end = 0;
  for (final sentence in sentencesOf(near)) {
    final start = near.indexOf(sentence, end);
    if (start < 0) return null;
    end = start + sentence.length;
    final said = _spoken(sentence);
    if (from + end > offset && said.length >= 12) {
      return (before: before, line: said);
    }
    if (start > 0 || from == 0) before = said;
  }
  return null;
}
