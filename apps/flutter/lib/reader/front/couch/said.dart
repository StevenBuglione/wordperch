import '../../../data/catalog.dart';
import '../../../data/edition.dart';
import '../../../data/progress.dart';
import '../../../domain/sentences.dart';
import '../../library_session.dart';

typedef Said = ({String? before, String line});

Future<Said?> whereTheyStopped(LibrarySession session, CatalogBook book) async {
  if (session.offline || book.loan != null || book.percent <= 0) return null;
  try {
    final editions = Editions(session.api);
    final edition = await editions.prepare(book.id);
    if (edition.layout == 'comic' || edition.layout == 'pdf-scan') return null;
    final place = await Progress(
      session.api,
      edition.id,
      session.reader.id,
    ).current();
    if (place == null || !edition.chapters.contains(place.href)) return null;
    return sentenceAt(
      await editions.chapter(edition, place.href),
      place.offset,
    );
  } on Object {
    return null;
  }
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
    final said = sentence.replaceAll(RegExp(r'\s+'), ' ').trim();
    if (from + end > offset && said.length >= 12) {
      return (before: before, line: said);
    }
    if (start > 0) before = said;
  }
  return null;
}
