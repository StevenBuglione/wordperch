import '../domain/study_page.dart';
import 'api.dart';
import 'api/models.g.dart' as wire;

class StudyFrames {
  StudyFrames(this.preview);
  final void Function(StudyPage)? preview;
  StudyPage? _result;

  static const lineLimit = 256 * 1024, limit = 32 * 1024 * 1024;

  Future<StudyPage> read(Stream<wire.StudyPage> frames) async {
    try {
      await for (final frame in frames) {
        if (add(frame)) break;
      }
    } on ApiFailure catch (e) {
      if (e.status == 502 &&
          (e.code == 'invalid_response' || e.code == 'line_too_large')) {
        throw const ApiFailure(422, 'study_unchecked');
      }
      rethrow;
    }
    return finish();
  }

  bool add(wire.StudyPage frame) {
    if (_result != null) return true;
    final page = StudyPage.read(frame.toJson());
    if (!page.preparing) {
      _result = page;
    } else if (page.sources.isNotEmpty) {
      preview?.call(page);
    }
    return _result != null;
  }

  StudyPage finish() =>
      _result ?? (throw const ApiFailure(0, 'incomplete_study'));
}
