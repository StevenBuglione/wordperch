import 'examples.dart';
import '../../catalog/sample_books.dart';
export 'examples.dart';

/// The next message has its own scope. A sent message never borrows it.
class ReadingScope {
  const ReadingScope.free() : ids = const [], library = false;
  const ReadingScope.all() : ids = const [], library = true;
  ReadingScope.only(Iterable<int> selected)
    : ids = List.unmodifiable(selected.toSet()),
      library = false;
  factory ReadingScope.from(int? book) => book == null
      ? const ReadingScope.free()
      : book < 0
      ? const ReadingScope.all()
      : ReadingScope.only([book]);
  final List<int> ids;
  final bool library;
  bool get free => !library && ids.isEmpty;
  int? get book => free
      ? null
      : library || ids.length > 1
      ? -1
      : ids.first;
  bool get tides => ids.length == 2 && ids.contains(0) && ids.contains(3);
  List<int> get matches => library ? const [0, 1, 3] : ids;
  String get label => library
      ? 'My library'
      : free
      ? 'No book'
      : ids.length == 1
      ? sampleBooks[ids.first].title
      : '${ids.length} books';
  Example classify(String input, {bool hasClips = false, Example? last}) {
    final q = input.toLowerCase();
    bool mentions(String s) => s.split('|').any(q.contains);
    if (hasClips) return Example.clips;
    if (free) return Example.free;
    if (tides) {
      if (mentions('quiz|test me')) return Example.quiz;
      if (mentions('guide')) return Example.guide;
      return Example.compare;
    }
    if (book != 0) {
      return mentions('compare') && matches.contains(0) && matches.contains(3)
          ? Example.compare
          : Example.discover;
    }
    if (mentions('catch me up|recap')) return Example.recap;
    if (mentions('what happened at the gate')) return Example.watch;
    if (mentions('where did i stop')) return Example.hand;
    if (mentions('timeline|when did')) return Example.time;
    if (mentions('what if')) return Example.whatIf;
    if (mentions('mother|relation|connect')) return Example.bond;
    if (mentions('trust|stay|at the gate|the key')) return Example.why;
    if (mentions('remember')) return Example.result;
    return last == Example.why ? Example.bond : Example.why;
  }
}

class Turn {
  Turn(
    this.prompt,
    this.answer,
    this.scope, {
    this.example,
    this.model = 'Sonnet 5.5',
    Iterable<String> attachments = const [],
  }) : clips = List.unmodifiable(attachments);
  factory Turn.sample(
    Example type,
    ReadingScope source,
    String model,
    Iterable<String> clips, {
    String? prompt,
  }) {
    final scope = type == Example.compare ? ReadingScope.only([0, 3]) : source;
    final answer = type != Example.discover || scope.library
        ? type.answer
        : scope.ids.length == 1
        ? sampleBooks[scope.ids.first].summary
        : 'Here are the openings and descriptions from your selection. Pick a source to read it alongside the others.';
    return Turn(
      prompt ?? type.prompt,
      answer,
      scope,
      example: type,
      model: model,
      attachments: clips,
    );
  }
  final String prompt, answer, model;
  final List<String> clips;
  final ReadingScope scope;
  final Example? example;
  late int event = switch (example) {
    Example.bond => 1,
    Example.whatIf => 2,
    _ => 0,
  };
  int choice = -1;
  String get title => example == Example.discover && !scope.library
      ? (scope.ids.length == 1 ? scope.label : 'Reading together')
      : example?.title ?? '';
  Turn copy() =>
      Turn(
          prompt,
          answer,
          scope,
          example: example,
          model: model,
          attachments: clips,
        )
        ..event = event
        ..choice = choice;
}
