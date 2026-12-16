import 'answer_part.dart';
import 'package:collection/collection.dart';
import '../data/api.dart';
import 'study_entry.dart';

enum AnswerBlock { summary, sources, trail, recall, compare, practice }

const _plain = [AnswerBlock.summary, AnswerBlock.sources];

/// The server may suggest a presentation, never a command. Validate the
/// complete plan before rendering any of it, as in Kotlin's AnswerLayout.
List<AnswerBlock> answerLayout(
  List<String> names,
  int count, {
  String? program,
  String question = '',
  bool written = false,
}) {
  if (count == 0) return _plain;
  if (names.isNotEmpty) {
    if (names.length < 2 ||
        names.length > 4 ||
        names.toSet().length != names.length) {
      return _plain;
    }
    final plan = <AnswerBlock>[];
    for (final name in names) {
      final block = AnswerBlock.values.firstWhereOrNull(
        (b) => name == '${b.name[0].toUpperCase()}${b.name.substring(1)}',
      );
      if (block == null) return _plain;
      plan.add(block);
    }
    const evidence = {
      AnswerBlock.sources,
      AnswerBlock.trail,
      AnswerBlock.compare,
    };
    final recall = plan.contains(AnswerBlock.recall);
    if (!plan.contains(AnswerBlock.summary) ||
        plan.where(evidence.contains).length != 1 ||
        recall && plan.first != AnswerBlock.recall ||
        plan.contains(AnswerBlock.practice) &&
            (recall || plan.last != AnswerBlock.practice)) {
      return _plain;
    }
    return [
      for (final block in plan)
        if (count == 1 && block == AnswerBlock.compare)
          AnswerBlock.sources
        else
          block,
    ];
  }
  const recall = [AnswerBlock.recall, ..._plain];
  const trail = [AnswerBlock.trail, AnswerBlock.summary];
  return switch (program) {
    'root = Stack([Trail(), Summary()])' => trail,
    'root = Stack([Recall(), Summary(), Sources()])' => recall,
    null when question.toLowerCase().contains('review') => recall,
    null
        when count > 1 &&
            (!written || question.toLowerCase().contains('over time')) =>
      trail,
    _ => _plain,
  };
}

String? missingWord(String line) {
  Match? word;
  for (final m in RegExp(r'[\p{L}]{4,}', unicode: true).allMatches(line)) {
    if (word == null || m.end - m.start > word.end - word.start) {
      word = m;
    }
  }
  return word == null ? null : line.replaceRange(word.start, word.end, '_____');
}

class BookAnswer {
  BookAnswer.fromJson(Json data, String requested)
    : question = data['question'] as String,
      title = data['title'] as String,
      subtitle = data['subtitle'] as String?,
      because = data['because'] as String?,
      written = data['written'] == true,
      usedNote = data['usedNote'] == true,
      empty = data['empty'] as String?,
      upTo = data['upTo'] as int?,
      momentsLabel = data['momentsLabel'] as String?,
      note = data['note'] as Json?,
      facts = List<String>.from(data['facts'] as List? ?? []),
      next = List<String>.from(data['followUps'] as List? ?? []),
      chapters = List<int>.from(data['chapters'] as List? ?? []),
      components = List<String>.from(data['components'] as List? ?? []),
      moments = List<Json>.from(data['moments'] as List? ?? []),
      parts = List<Json>.from(
        data['parts'] as List? ?? [],
      ).map(AnswerPart.new).toList() {
    if (question != requested) {
      throw const FormatException('Different question');
    }
    for (final moment in moments) {
      final chapter = moment['chapter'] as int;
      final start = moment['start'] as int;
      final end = moment['end'] as int;
      final href = moment['href'] as String;
      final quote = moment['quote'] as String;
      if (chapter < 1 ||
          upTo == null ||
          chapter > upTo! ||
          start < 0 ||
          end <= start ||
          href.trim().isEmpty ||
          quote.trim().isEmpty) {
        throw const FormatException('Invalid source');
      }
    }
    layout = answerLayout(
      components,
      moments.length,
      program: data['openUi'] as String?,
      question: question,
      written: written,
    );
  }
  final String question, title;
  final String? subtitle, because, empty, momentsLabel;
  final bool written, usedNote;
  final int? upTo;
  final List<String> facts, next, components;
  final List<int> chapters;
  final List<Json> moments;
  final List<AnswerPart> parts;
  final Json? note;
  late final List<AnswerBlock> layout;
  late final ordered = mergeSortByChapter();
  List<Json> mergeSortByChapter() {
    final list = moments.toList();
    mergeSort<Json>(
      list,
      compare: (a, b) => (a['chapter'] as int).compareTo(b['chapter'] as int),
    );
    return list;
  }

  Iterable<String> get lines => facts.toSet().where(
    (line) => line.toLowerCase() != because?.toLowerCase(),
  );
  String? card(String prompt) {
    final body = {?because, ...facts}.join(' ').trim();
    if (!written || moments.isEmpty || body.isEmpty) return null;
    return StudyEntry(EntryFormat.flashcard, prompt, back: body).body;
  }

  Json? annotation(String body) {
    final source = moments.lastOrNull;
    if (source == null) return null;
    final quote = (source['quote'] as String).replaceFirst(RegExp(r'…$'), '');
    if (quote.isEmpty ||
        quote.length != (source['end'] as int) - (source['start'] as int)) {
      return null;
    }
    return {
      for (final k in ['href', 'start', 'end', 'chapter']) k: source[k],
      'quote': quote,
      'body': body,
    };
  }
}
