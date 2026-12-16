import 'dart:math' as math;
import '../../app/destination.dart';
import '../../catalog/samples.dart';
import '../../domain/book.dart';
import 'content.dart';

const privateIdeas = {
  Destination.research,
  Destination.manuscript,
  Destination.discoveries,
  Destination.nudge,
};
typedef Prompt = (String, Destination, String);
typedef SavedDiscovery = ({String title, Discovery state});

/// One route owns one exploration step. A saved point copies the entire trail.
class Discovery {
  Discovery(
    this.page,
    this.origin,
    this.passage, {
    this.prompt = '',
    this.parent,
    this.family = true,
    int? source,
  }) {
    final previous = parent;
    model = switch (page) {
      Destination.simulate || Destination.critique => true,
      Destination.lesson ||
      Destination.slides ||
      Destination.manuscript ||
      Destination.proof => previous?.model ?? true,
      _ => false,
    };
    loss = previous?.loss ?? 10;
    price = previous?.price ?? 12;
    proof = source ?? previous?.reference ?? 2;
    draft = previous?.draft ?? '';
    if (page == Destination.manuscript && draft.isEmpty) {
      draft = model
          ? 'Try a six-month subscription with 100 members. At \$$price a month and $loss% monthly churn, about ${members(6)} will remain. Interview people who leave before investing in new signups.'
          : 'Elin teaches Mara to read the tide. Jory gives her the time to act. The map is a lesson in judgment as much as navigation.';
    }
    if (page == Destination.simulate) {
      final percent = RegExp(r'(\d{1,3})\s*%').firstMatch(prompt);
      if (percent != null) loss = int.parse(percent[1]!).clamp(0, 30);
    }
  }
  final Destination page;
  final Discovery? parent;
  final Book origin;
  final String passage, prompt;
  final bool family;
  late final bool model;
  late int loss, price, proof;
  late String draft;
  int slide = 0, month = 6, choice = -1;
  bool evidence = false, later = false;
  int members(int m) => (100 * math.pow(1 - loss / 100, m)).round();
  int get revenue => members(month) * price;
  Iterable<Discovery> get trail sync* {
    if (parent != null) yield* parent!.trail;
    yield this;
  }

  Discovery child(Destination next, {String question = '', int? source}) =>
      Discovery(
        next,
        origin,
        passage,
        parent: this,
        prompt: question,
        family: !RegExp(
          'jory|key|trust',
          caseSensitive: false,
        ).hasMatch(question),
        source: source,
      );
  Discovery copy() =>
      Discovery(
          page,
          origin,
          passage,
          parent: parent?.copy(),
          prompt: prompt,
          family: family,
          source: proof,
        )
        ..loss = loss
        ..price = price
        ..month = month
        ..draft = draft
        ..slide = slide
        ..choice = choice
        ..evidence = evidence
        ..later = later;
  String get title =>
      page == Destination.kinship && !family ? 'Why Jory?' : ideas[page]!.$1;
  String get response => switch (page) {
    Destination.kinship when !family =>
      'Jory’s watch was over. He could have left, but he chose to wait. Mara may be responding to that small act when she gives him the key.',
    Destination.simulate =>
      'Start with 100 subscribers and no new signups. Losing $loss% each month leaves about ${members(6)} after six months. Change the assumptions to see the effect.',
    Destination.lesson when !model => 'What did Elin teach Mara to count?',
    Destination.anchorIdea when !passage.contains('Mara traced') =>
      'Which detail stands out to you? Keep the passage here while you compare it with another book.',
    _ => ideas[page]!.$2,
  };
  int get reference => switch (page) {
    Destination.kinship => family ? 0 : 1,
    Destination.threadline || Destination.fork => 1,
    Destination.contrast || Destination.research => 3,
    Destination.findings => 5,
    Destination.proof => proof,
    Destination.anchorIdea => 6,
    _ => model ? 4 : 2,
  };
  (String, String) cite(int i) => switch (i) {
    3 => (
      'A World of Tides  ·  Ch. 1',
      'The pull of the Moon raises the water in a slow rhythm.',
    ),
    4 => (
      'The Reader’s Club  ·  Ch. 4',
      'A full room on opening night tells you little. Count the people who return every month.',
    ),
    5 => (
      'Harbour Almanac  ·  Fictional web result',
      'The time on a tide table belongs to a place and a date. Never read it as a rule for every harbour.',
    ),
    6 => (origin.title, passage),
    _ => ('The River Gate  ·  Ch. ${moments[i].chapter}', moments[i].passage),
  };
  List<Prompt> get next {
    const map = (
      'Story map',
      Destination.ideas,
      'Show me how they’re connected.',
    );
    const timeline = (
      'Timeline',
      Destination.threadline,
      'Show me how this unfolded.',
    );
    const branch = ('What if?', Destination.fork, 'What if Jory had left?');
    const compare = (
      'Compare books',
      Destination.contrast,
      'Have I read about tides elsewhere?',
    );
    const write = (
      'Make a draft',
      Destination.manuscript,
      'Turn this into a draft.',
    );
    const learn = (
      'Quiz me',
      Destination.lesson,
      'Let me try explaining this.',
    );
    const club = (
      'Try a model',
      Destination.simulate,
      'How would subscriptions work in a reading club?',
    );
    return switch (page) {
      Destination.ideas || Destination.livevoice || Destination.handset => [
        ('Her mother', Destination.kinship, 'Who is her mother?'),
        timeline,
      ],
      Destination.kinship => [
        timeline,
        family
            ? ('His choice', Destination.kinship, 'Why did she trust Jory?')
            : branch,
      ],
      Destination.threadline => [branch, compare],
      Destination.fork => [compare, write],
      Destination.contrast => [
        (
          'Look it up',
          Destination.research,
          'Could we check outside the book?',
        ),
        learn,
      ],
      Destination.findings => [write, map],
      Destination.simulate => [
        ('Challenge it', Destination.critique, 'What are we overlooking?'),
        write,
      ],
      Destination.critique => [write, club],
      Destination.manuscript => [
        ('Present', Destination.slides, 'Make three slides.'),
        learn,
      ],
      Destination.slides => [learn, write],
      Destination.lesson => [model ? club : map, write],
      Destination.unavailable => [map, timeline],
      Destination.anchorIdea => [compare, club],
      _ => [],
    };
  }
}
