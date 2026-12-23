enum SheetLayout { kept, questions, cards }

class SheetPoint {
  const SheetPoint(this.id, this.words, {this.question, this.heading});
  final String id, words;
  final String? question, heading;
}

class SheetNote {
  const SheetNote({
    required this.id,
    required this.title,
    required this.points,
    this.short,
  });
  final String id, title;
  final String? short;
  final List<SheetPoint> points;
}

class NoteRule {
  const NoteRule(this.id, this.words, {this.trouble});
  final String id, words;
  final String? trouble;
}
