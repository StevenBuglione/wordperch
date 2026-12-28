import 'wire_values.dart';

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

int? printedChapter(Object? chapter, {required bool numbered}) =>
    numbered && chapter is int && chapter > 0 ? chapter : null;

class StudyPage {
  StudyPage._(Json value)
    : mode = value['mode'] as String,
      upTo = value['upTo'] as int?,
      chapter = value['chapter'] as int?,
      first = value['from'] as int?,
      numbered = value['numbered'] as bool? ?? true,
      person = value['person'] as String?,
      preparing = value['preparing'] as bool? ?? false,
      cached = value['cached'] as bool? ?? false,
      message = value['message'] as String?,
      code = value['code'] as String?,
      withheld = value['withheld'] as int? ?? 0,
      sources = items(value, 'sources'),
      blocks = items(value, 'blocks');
  final String mode;
  final int? upTo, chapter, first;
  final String? person, message, code;
  final bool preparing, cached, numbered;
  final int withheld;
  final List<Json> sources, blocks;

  factory StudyPage.read(Json data) {
    try {
      final value = StudyPage._(data);
      if (items(data, 'questions').isEmpty && value._valid()) return value;
    } on TypeError catch (_) {}
    throw const ApiFailure(422, 'study_unchecked');
  }

  bool _valid() {
    if (withheld < 0 || first != null && first! < 1) return false;
    if (sources.length > 32 || blocks.length > 36) return false;
    for (final source in sources) {
      final n = source['chapter'] as int,
          quote = source['quote'] as String,
          start = source['start'] as int;
      if (n < 0 ||
          n > 0 && n < (first ?? 1) ||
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
    return true;
  }

  int? printed(Object? chapter) => printedChapter(chapter, numbered: numbered);

  bool canSave(int index) {
    final b = blocks[index];
    return (mode == 'explain' || mode == 'recap') &&
        b['ai'] == true &&
        (b['sources'] as List).length == 1 &&
        explanationKinds.contains(b['kind']) &&
        (b['text'] as String? ?? '').trim().isNotEmpty;
  }

  bool get failed => mode == 'error' && message != null;
  bool get generated => blocks.any((b) => b['ai'] == true);
}

String clipped(String text, int max) {
  if (text.length <= max) return text;
  var stop = max - 1;
  if (text.codeUnitAt(stop - 1) & 0xfc00 == 0xd800) stop--;
  final space = text.lastIndexOf(' ', stop - 1);
  if (space >= max ~/ 2) stop = space;
  return '${text.substring(0, stop).replaceFirst(RegExp(r'[ ,;:—–-]+$'), '')}…';
}
