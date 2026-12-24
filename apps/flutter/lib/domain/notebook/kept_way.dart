import '../notebook_visuals/note_sheet.dart';
import '../wire_values.dart' show Json, items;
import 'block.dart';
import 'note_page.dart';
import 'page_sheet.dart';

class KeptRule {
  const KeptRule({
    required this.id,
    required this.words,
    this.book,
    this.title,
    this.newer,
    this.newerIn,
    this.byAgent = false,
  });

  factory KeptRule.fromJson(Json json) {
    final newer = json['setAsideBy'] as Json?;
    return KeptRule(
      id: json['id'] as String,
      words: json['words'] as String,
      book: json['book'] as String?,
      title: json['bookTitle'] as String?,
      newer: newer?['words'] as String?,
      newerIn: newer?['onlyIn'] as String?,
      byAgent: json['author'] == 'agent',
    );
  }

  static const longest = 240;

  final String id, words;
  final String? book, title, newer, newerIn;
  final bool byAgent;

  bool followedIn(String? book) =>
      newer == null && (this.book == null || this.book == book);
  NoteRule get shown => NoteRule(
    id,
    words,
    only: book == null ? null : title ?? '',
    newer: newer,
    newerIn: newerIn,
  );
}

class KeptTrial {
  const KeptTrial({
    required this.id,
    required this.blocks,
    required this.changes,
    this.rule,
    this.layout,
  });

  factory KeptTrial.fromJson(Json json) => KeptTrial(
    id: json['id'] as String,
    blocks: [
      for (final block in items(json, 'blocks')) PageBlock.fromJson(block),
    ],
    changes: json['changes'] == true,
    rule: json['rule'] as String?,
    layout: switch (json['layout']) {
      final String layout => layoutNamed(layout),
      _ => null,
    },
  );

  final String id;
  final String? rule;
  final SheetLayout? layout;
  final List<PageBlock> blocks;
  final bool changes;
}

class KeptWay {
  const KeptWay({
    this.layout = SheetLayout.kept,
    this.rules = const [],
    this.page,
    this.title,
    this.trial,
    this.canTry = false,
  });

  factory KeptWay.fromJson(Json json) => KeptWay(
    layout: layoutNamed(json['layout']),
    rules: [for (final rule in items(json, 'rules')) KeptRule.fromJson(rule)],
    page: switch (json['page']) {
      final Json page => NotePage.fromJson(page),
      _ => null,
    },
    title: json['bookTitle'] as String?,
    trial: switch (json['trial']) {
      final Json trial => KeptTrial.fromJson(trial),
      _ => null,
    },
    canTry: json['canTry'] == true,
  );

  final SheetLayout layout;
  final List<KeptRule> rules;
  final NotePage? page;
  final String? title;
  final KeptTrial? trial;
  final bool canTry;

  KeptRule? rule(String? id) =>
      rules.where((rule) => rule.id == id).firstOrNull;
  bool canShow(String rule) =>
      canTry && (this.rule(rule)?.followedIn(page?.card.book) ?? false);
  KeptRule? cameAfter(KeptWay was) {
    final fresh = [
      for (final rule in rules)
        if (was.rule(rule.id) == null) rule,
    ];
    return fresh.length == 1 ? fresh.single : null;
  }

  bool lacks(SheetLayout wanted) {
    final page = this.page;
    if (!canTry || page == null) return false;
    final points = pageSheet(page).points;
    return switch (wanted) {
      SheetLayout.kept => false,
      SheetLayout.questions => points.every((point) => point.question == null),
      SheetLayout.cards => points.every((point) => point.heading == null),
    };
  }
}
