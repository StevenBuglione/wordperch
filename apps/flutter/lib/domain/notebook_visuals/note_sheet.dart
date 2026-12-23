import 'same_items.dart';

enum SheetLayout { kept, questions, cards }

class SheetPoint {
  const SheetPoint(this.id, this.words, {this.question, this.heading});
  final String id, words;
  final String? question, heading;

  @override
  bool operator ==(Object other) =>
      other is SheetPoint &&
      other.id == id &&
      other.words == words &&
      other.question == question &&
      other.heading == heading;
  @override
  int get hashCode => Object.hash(id, words, question, heading);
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

  @override
  bool operator ==(Object other) =>
      other is SheetNote &&
      other.id == id &&
      other.title == title &&
      other.short == short &&
      sameItems(other.points, points);
  @override
  int get hashCode => Object.hash(id, title, short, points.length);
}

class NoteRule {
  const NoteRule(this.id, this.words, {this.trouble});
  final String id, words;
  final String? trouble;
}
