import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'reading_settings.dart';

ReadingWay? _wayOf(CompletedChapter chapter) => switch (chapter.mode) {
  CompletedChapterMode.page => ReadingWay.page,
  CompletedChapterMode.focus => ReadingWay.focus,
  CompletedChapterMode.listen => ReadingWay.listen,
  CompletedChapterMode.tv || CompletedChapterMode.coverage => null,
};

Future<ReadingWay?> lastWayAnywhere(Api api, String edition) async {
  final CompletedChapters done;
  try {
    done = await ApiCalls(api)
        .getCompletedChapters(edition: edition)
        .timeout(const Duration(seconds: 2));
  } on Exception {
    return null;
  }
  CompletedChapter? last;
  for (final one in done.chapters) {
    if (_wayOf(one) != null && one.at > (last?.at ?? 0)) last = one;
  }
  return last == null ? null : _wayOf(last);
}
