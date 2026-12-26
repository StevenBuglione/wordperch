import 'recording.dart';

bool chapterCanStart(Recording recording, int index, RecordedPlace here) {
  final chapter = recording.chapters.elementAtOrNull(index);
  if (chapter == null || index == 0 || here.part != chapter.part) return false;
  final before = recording.chapters[index - 1], end = chapter.end;
  return before.part == chapter.part &&
      here.at > before.start &&
      here.at != chapter.start &&
      (end == null || here.at < end);
}

bool chapterCanGo(Recording recording, int index) {
  final part = recording.chapters.elementAtOrNull(index)?.part;
  return part != null &&
      recording.chapters.where((other) => other.part == part).length > 1;
}
