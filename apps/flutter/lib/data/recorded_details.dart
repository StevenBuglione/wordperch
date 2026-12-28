import 'api.dart';
import 'api/models.g.dart';
import 'audiobooks.dart';
import 'discovery.dart';
import 'plays_here.dart';

abstract final class RecordedDetails {
  static const _place = 'heard:';

  static String hrefOf(int chapter) => '$_place$chapter';
  static int? chapterOf(String? href) =>
      href == null || !href.startsWith(_place)
      ? null
      : int.tryParse(href.substring(_place.length));

  static Details of(Json found, AudiobookDetails copy, double rate) {
    final recording = recordingOf(copy);
    final place = copy.audiobook.place;
    final at = place == null ? null : AudiobookJournal.at(place);
    final here = at == null ? null : recording.chapterAt(at);
    int minutes(int length) => (length / rate / 60000).round().clamp(1, 99999);
    return Details.fromJson({
      ...found,
      'book': {
        ...found['book'] as Json,
        if (here != null) 'chapter': here + 1,
        if (here != null) 'chapterTitle': recording.chapters[here].title,
      },
      'sections': [
        for (final (i, chapter) in recording.chapters.indexed)
          {
            'index': i,
            'href': hrefOf(i),
            'chapter': i + 1,
            'title': chapter.title,
            if ((chapter.title ?? '').trim().isEmpty) ...{
              'part': i + 1,
              'parts': recording.chapters.length,
            },
            'length': recording.lengthOf(i) ?? 0,
            if (recording.lengthOf(i) case final length?)
              'heard': minutes(length),
            'completed': here != null && i < here,
            'unheard': !partPlaysHere(copy.parts[chapter.part]),
          },
      ],
    }, recording: copy);
  }
}
