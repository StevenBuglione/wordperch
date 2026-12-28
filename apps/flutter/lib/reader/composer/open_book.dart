import '../../data/catalog.dart';
import '../../data/voice_receipts.dart';
import '../../domain/text_anchor.dart';
import '../chapter_name.dart';
import '../live/talk.dart';
import '../place_store.dart';
import '../reading_session.dart';
import '../voice/deeds.dart';
import '../voice/reader_hands.dart';

typedef PagePassage = ({String href, ReadRange range, String quote});

class OpenBook {
  const OpenBook(
    this.book,
    this.reader,
    this.places, {
    required this.talked,
    required this.contents,
  });
  final CatalogBook book;
  final ReadingSession reader;
  final Places places;
  final void Function(VoiceDeeds? deeds) talked;
  final void Function() contents;

  int? get chapter => chapterHeard(reader, (reader.section, reader.offset));

  ReadRange? _chosen(PagePassage? passage) {
    if (passage == null || passage.href != reader.href) return null;
    final (:start, :end) = passage.range;
    return anchorQuote(reader.text, start, end) == passage.quote
        ? selectedWords(reader.text, passage.range)
        : null;
  }

  TalkPage? talkPage(PagePassage? passage, {required void Function() plays}) {
    final words = reader.text;
    if (words.isEmpty) return null;
    final chosen = _chosen(passage);
    final offset = (chosen?.start ?? reader.visiblePage?.start ?? reader.offset)
        .clamp(0, words.length - 1);
    if (words.substring(offset).trim().isEmpty) return null;
    final place = (href: reader.href, offset: offset);
    return (
      place: place,
      deeds: VoiceDeeds(
        SessionHands(reader, places, place),
        VoiceReceipts(reader.editions.api),
        until: chosen?.end,
        contents: contents,
      )..onPlaying = plays,
    );
  }
}
