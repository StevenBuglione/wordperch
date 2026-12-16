import '../data/api.dart';
import '../data/discovery.dart' show items;

const explanationKinds = {
  'Meaning',
  'Context',
  'Definition',
  'Motivation',
  'TurningPoint',
  'Reasoning',
  'Analogy',
  'Recap',
};
const studyBlocks = {
  'Meaning',
  'Detail',
  'Context',
  'Definition',
  'Contrast',
  'Timeline',
  'Connections',
  'TurningPoint',
  'Evidence',
  'Highlights',
  'Question',
  'Recap',
  'Characters',
  'Reasoning',
  'Analogy',
  'Motivation',
};
const questionKinds = {
  'Choice',
  'Recall',
  'Sequence',
  'Match',
  'TrueFalse',
  'Cloze',
  'Attribution',
  'Cause',
  'Motivation',
};

/// A whole server frame. All source indexes, spoiler limits and challenges
/// are validated before the first widget can read one.
class StudyPage {
  StudyPage._(Json value)
    : mode = value['mode'] as String,
      upTo = value['upTo'] as int?,
      chapter = value['chapter'] as int?,
      first = value['from'] as int?,
      person = value['person'] as String?,
      session = value['session'] as String?,
      requested = value['requested'] as int?,
      preparing = value['preparing'] as bool? ?? false,
      cached = value['cached'] as bool? ?? false,
      message = value['message'] as String?,
      withheld = value['withheld'] as int? ?? 0,
      record = value['record'] as Json? ?? const {},
      sources = items(value, 'sources'),
      blocks = items(value, 'blocks'),
      questions = items(value, 'questions'),
      results = (value['results'] as List? ?? const []).cast<bool>().toList();
  final String mode;
  final int? upTo, chapter, first, requested;
  final String? session, person, message;
  final bool preparing, cached;
  final int withheld;
  final Json record;
  final List<Json> sources, blocks, questions;
  final List<bool> results;

  factory StudyPage.read(Json data) {
    try {
      final value = StudyPage._(data);
      if (value._valid()) return value;
    } on TypeError {
      // Same error for an unexpected type and an ungrounded component.
    }
    throw const ApiFailure(422, 'study_unchecked');
  }

  bool _valid() {
    for (final key in ['complete', 'correct', 'attempts', 'pending', 'total']) {
      if (record[key] != null && record[key] is! int) return false;
    }
    for (final key in ['weak', 'recent']) {
      if (record[key] != null &&
          !(record[key] as List).every((v) => v is String)) {
        return false;
      }
    }
    if (requested != null && (requested! < 1 || requested! > 10) ||
        withheld < 0 ||
        first != null && first! < 1) {
      return false;
    }
    if (sources.length > 32 ||
        blocks.length > 36 ||
        questions.length > 10 ||
        results.length > questions.length) {
      return false;
    }
    for (final source in sources) {
      final n = source['chapter'] as int,
          quote = source['quote'] as String,
          start = source['start'] as int;
      if (n < (first ?? 1) ||
          n > (upTo ?? 0) ||
          chapter != null && n != chapter ||
          start < 0 ||
          (source['end'] as int) <= start ||
          quote.trim().isEmpty ||
          source['href'] is! String ||
          person != null && !quote.contains(person!)) {
        return false;
      }
      if (source['names'] != null &&
          !(source['names'] as List).every((n) => n is String)) {
        return false;
      }
    }
    bool linked(Object? index) =>
        index is int && index >= 0 && index < sources.length;
    for (final block in blocks) {
      final refs = block['sources'] as List;
      if (block['ai'] != null && block['ai'] is! bool ||
          !studyBlocks.contains(block['kind']) ||
          refs.isEmpty ||
          !refs.every(linked)) {
        return false;
      }
      final value = block['text'] as String? ?? '';
      if (block['kind'] == 'Detail' &&
          (value.trim().isEmpty ||
              !(sources[refs.first as int]['quote'] as String)
                  .toLowerCase()
                  .contains(value.toLowerCase()))) {
        return false;
      }
    }
    for (final question in questions) {
      final options = question['options'] as List,
          correct = question['correct'] as List;
      if (question['ai'] != null && question['ai'] is! bool ||
          !questionKinds.contains(question['kind']) ||
          !linked(question['source']) ||
          (question['prompt'] as String).trim().isEmpty ||
          question['why'] is! String ||
          options.isEmpty ||
          options.length > 8 ||
          !options.every((v) => v is String) ||
          correct.isEmpty ||
          correct.toSet().length != correct.length ||
          correct.any((v) => v is! int || v < 0 || v >= options.length) ||
          correct.length != (ordered(question) ? options.length : 1)) {
        return false;
      }
    }
    return true;
  }

  static bool ordered(Json question) =>
      const {'Sequence', 'Match'}.contains(question['kind']);
  bool canSave(int index) {
    final b = blocks[index];
    return (mode == 'explain' || mode == 'recap') &&
        b['ai'] == true &&
        (b['sources'] as List).length == 1 &&
        explanationKinds.contains(b['kind']) &&
        (b['text'] as String? ?? '').trim().isNotEmpty;
  }

  bool get resumable =>
      mode == 'quiz' &&
      cached &&
      session != null &&
      session!.trim().isNotEmpty &&
      questions.length > results.length;
  bool get generated => blocks.any((b) => b['ai'] == true);
}

Json? studyIntent(String? question) {
  final q = question?.trim().toLowerCase();
  if (q == null) return null;
  if (q == 'resume my quiz.') {
    return {'mode': 'quiz', 'resumeOnly': true, 'choice': 'source'};
  }
  final n = RegExp(r'\bchapter\s+(\d{1,5})\b').firstMatch(q)?.group(1);
  final chapter = n == null ? null : int.tryParse(n);
  if (RegExp(
    r'^(?:please )?(?:quiz me|test me|quick quiz|give me a quiz|quiz on|quiz$)\b',
  ).hasMatch(q)) {
    return {
      'mode': 'quiz',
      'chapter': ?chapter,
      'count': chapter != null
          ? 3
          : q.contains('ten ') || q.contains('10 ')
          ? 10
          : q.contains('three ') || q.contains('3 ')
          ? 3
          : 5,
    };
  }
  if (RegExp(
    r'^(?:please )?(?:catch me up|recap|summari[sz]e (?:chapter|the book|what i)|give me a (?:two-minute |quick |deep )?recap)\b',
  ).hasMatch(q)) {
    return {
      'mode': 'recap',
      'chapter': ?chapter,
      'depth': q.contains('quick')
          ? 'quick'
          : q.contains('deep')
          ? 'deep'
          : 'standard',
    };
  }
  return null;
}

String clipped(String text, int max) {
  if (text.length <= max) return text;
  var stop = max - 1;
  if (text.codeUnitAt(stop - 1) & 0xfc00 == 0xd800) stop--;
  final space = text.lastIndexOf(' ', stop - 1);
  if (space >= max ~/ 2) stop = space;
  return '${text.substring(0, stop).replaceFirst(RegExp(r'[ ,;:—–-]+$'), '')}…';
}
