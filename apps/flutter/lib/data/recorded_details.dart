import 'api.dart';
import 'api/models.g.dart';
import 'audiobooks.dart';
import 'discovery.dart';

abstract final class RecordedDetails {
  static const _place = 'heard:';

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
            'href': '$_place$i',
            'chapter': i + 1,
            'title': chapter.title,
            'length': recording.lengthOf(i) ?? 0,
            if (recording.lengthOf(i) case final length?)
              'heard': minutes(length),
            'completed': here != null && i < here,
          },
      ],
    });
  }

  static double shareOf(AudiobookDetails copy) {
    final place = copy.audiobook.place;
    if (place == null) return 0;
    final recording = recordingOf(copy);
    final at = AudiobookJournal.at(place);
    final chapter = recording.chapterAt(at);
    final length = chapter == null ? null : recording.lengthOf(chapter);
    return length == null
        ? 0
        : ((at.at - recording.chapters[chapter!].start) / length).clamp(0, 1);
  }
}
