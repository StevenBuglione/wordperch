import '../domain/text_anchor.dart';
import 'api.dart';
import 'catalog.dart';
import 'discovery.dart';
import 'edition.dart';
import 'progress.dart';

typedef NoteStart = ({String href, int offset, String quote, int? chapter});

/// Notebook.NewEntry uses the paragraph at the last checkpoint. Only the
/// verified block is loaded, so keep the section offset separate from it.
({int start, String quote})? paragraphAt(String text, int offset) {
  final breaks = RegExp(r'\n\s*\n');
  int start = 0;
  ({int start, String quote})? last;
  for (final cut in [...breaks.allMatches(text), null]) {
    final end = cut?.start ?? text.length;
    final raw = text.substring(start, end);
    final value = raw.trim();
    if (value.isNotEmpty) {
      final at = start + raw.length - raw.trimLeft().length;
      var limit = value.length.clamp(0, 4000);
      if (!validOffsets(value, 0, limit)) limit--;
      last = (start: at, quote: value.substring(0, limit));
      if (offset < at + value.length) return last;
    }
    start = cut?.end ?? end;
  }
  return last;
}

Future<NoteStart?> noteStart(Api api, String reader, String book) async {
  if (api.isDisplay) throw const ApiFailure(403, 'reader_required');
  final service = Editions(api);
  final edition = await service.prepare(book);
  if (edition.chapters.isEmpty) return null;
  final place = await Progress(api, edition.id, reader).current();
  final href = edition.chapters.contains(place?.href)
      ? place!.href
      : edition.chapters.first;
  final section = edition.blocks(href);
  if (section.isEmpty) return null;
  final block =
      section.where((b) => b.start <= (place?.offset ?? 0)).lastOrNull ??
      section.first;
  final passage = paragraphAt(
    await service.block(edition.id, block),
    (place?.offset ?? block.start) - block.start,
  );
  if (passage == null) return null;
  final info = await Catalog(api).details(book);
  final chapter =
      items(
            info,
            'sections',
          ).where((s) => s['href'] == href).firstOrNull?['chapter']
          as int?;
  return (
    href: href,
    offset: block.start + passage.start,
    quote: passage.quote,
    chapter: chapter,
  );
}
