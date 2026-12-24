import 'same_items.dart';

enum SheetLayout { kept, questions, cards }

class SheetPoint {
  const SheetPoint(
    this.id,
    this.words, {
    this.question,
    this.heading,
    this.place,
  });
  final String id, words;
  final String? question, heading, place;
  String? get beside => question ?? place;

  @override
  bool operator ==(Object other) =>
      other is SheetPoint &&
      other.id == id &&
      other.words == words &&
      other.question == question &&
      other.heading == heading &&
      other.place == place;
  @override
  int get hashCode => Object.hash(id, words, question, heading, place);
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

  static const pictured = 3;

  bool get tellsLayouts =>
      points.length > 1 && points.any((point) => point.question != null);
  SheetNote get picture => points.length <= pictured
      ? this
      : SheetNote(
          id: id,
          title: title,
          short: short,
          points: points.sublist(0, pictured),
        );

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
  const NoteRule(this.id, this.words, {this.only, this.newer, this.newerIn});
  final String id, words;
  final String? only, newer, newerIn;
  bool get followed => newer == null || newerIn != null;
}

class RuleTrial {
  const RuleTrial(this.rule, this.after, {this.changes = true});
  final NoteRule rule;
  final SheetNote after;
  final bool changes;
}

class NotesWay {
  const NotesWay({
    required this.kept,
    required this.page,
    this.own = true,
    this.trying,
    this.rules = const [],
    this.fresh,
    this.trial,
    this.looking = false,
    this.changed = false,
    this.followed = false,
    this.canShow = true,
    this.tried = false,
  });
  final SheetLayout kept;
  final SheetNote page;
  final bool own, looking, changed, followed, canShow, tried;
  final SheetLayout? trying;
  final List<NoteRule> rules;
  final NoteRule? fresh;
  final RuleTrial? trial;

  SheetLayout get shown => trying ?? kept;
  SheetNote get picture => trial?.after ?? (tried ? page : page.picture);
  int get leftOut {
    final after = {
      for (final point in trial?.after.points ?? page.points) point.id,
    };
    return page.points.where((point) => !after.contains(point.id)).length;
  }

  bool get asking => trial != null || shown != kept;
  List<SheetLayout> get others => [
    for (final layout in SheetLayout.values)
      if (layout != shown) layout,
  ];
}
