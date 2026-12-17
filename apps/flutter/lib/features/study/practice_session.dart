import 'package:flutter/foundation.dart';
import '../../app/destination.dart';

typedef Challenge = ({
  String title,
  List<String> choices,
  List<int> solution,
  String reason,
});
const drills = <Destination, Challenge>{
  Destination.pairs: (
    title: 'Match each person to a clue',
    choices: ['Mara', 'The watch', 'Jory', 'The lesson', 'Elin', 'The key'],
    solution: [0, 5, 2, 1, 4, 3],
    reason: 'Mara brings the key. Jory stays on watch. Elin teaches Mara.',
  ),
  Destination.order: (
    title: 'What happened first?',
    choices: [
      'Mara hands over the key',
      'Elin explains the map',
      'Jory stays late',
    ],
    solution: [1, 2, 0],
    reason: 'The lesson comes first, then the watch and the key.',
  ),
  Destination.bank: (
    title: 'Mara traced the ___ on the ___.',
    choices: ['bell', 'map', 'tide lines', 'gate'],
    solution: [2, 1],
    reason: 'The tide lines show how much time remains.',
  ),
  Destination.boolean: (
    title: 'Jory left as soon as the bell rang.',
    choices: ['True', 'False'],
    solution: [1],
    reason: 'He stayed beyond his watch.',
  ),
  Destination.locate: (
    title: 'Find the line that shows a choice',
    choices: [
      'The bell had rung an hour ago.',
      'Jory was still at the gate.',
      'He had stayed long past his watch, though no one had asked him to.',
    ],
    solution: [2],
    reason: 'No one asked him to stay. He chose to.',
  ),
  Destination.visual: (
    title: 'Which scene comes before the watch?',
    choices: ['The key', 'The lesson', 'The gate'],
    solution: [1],
    reason: 'Elin shows Mara the map in Chapter 2.',
  ),
  Destination.fact: (
    title: 'What causes the change described here?',
    choices: ['The pull of the Moon', 'The sound of a bell', 'Wind alone'],
    solution: [0],
    reason: 'The passage identifies the Moon’s pull.',
  ),
  Destination.spoken: (
    title: 'Who taught Mara to read tides?',
    choices: ['Elin', 'Jory'],
    solution: [0],
    reason: 'Her mother, Elin, taught her.',
  ),
};

class Attempt extends ChangeNotifier {
  Attempt(this.page) : challenge = drills[page]!;
  final Destination page;
  final Challenge challenge;
  final selected = <int>[];
  final matched = <int>{};
  bool solved = false, retry = false;
  bool get pairs => page == Destination.pairs;
  String get title => page != Destination.bank
      ? challenge.title
      : selected.fold(
          challenge.title,
          (s, i) => s.replaceFirst('___', challenge.choices[i]),
        );
  String get message {
    if (solved) return 'That’s it. ${challenge.reason}';
    if (retry) {
      return pairs
          ? 'Try again. Think about each person’s role.'
          : 'Try again. Look for the clue in the passage.';
    }
    return switch (page) {
      Destination.pairs => 'Choose a person and then a clue.',
      Destination.order => 'Tap each event in order.',
      Destination.bank => 'Choose the missing words in order.',
      _ => 'Choose one answer.',
    };
  }

  void reset() {
    selected.clear();
    matched.clear();
    retry = solved = false;
    notifyListeners();
  }

  void choose(int index) {
    if (solved || matched.contains(index)) return;
    final key = challenge.solution;
    retry = false;
    if (pairs) {
      final left = selected.firstOrNull;
      selected.clear();
      if (left == null || left.isEven == index.isEven) {
        selected.add(index);
      } else {
        if (key.indexOf(left) ~/ 2 == key.indexOf(index) ~/ 2) {
          matched.addAll([left, index]);
        } else {
          retry = true;
        }
        solved = matched.length == key.length;
      }
    } else if (!selected.remove(index)) {
      if (selected.length == key.length) selected.clear();
      selected.add(index);
      if (selected.length == key.length) {
        solved = listEquals(selected, key);
        retry = !solved;
      }
    }
    notifyListeners();
  }
}

typedef QuizCard = ({
  String prompt,
  List<String> choices,
  int answer,
  String hint,
  String why,
  int source,
});
const quiz = [
  (
    prompt: 'What tells Mara how much time is left before the gate closes?',
    choices: ['The ferry bell', 'The tide lines', 'Jory’s watch'],
    answer: 1,
    hint: 'What did her mother teach her to read?',
    why: 'Each line on the map marks one hour.',
    source: 0,
  ),
  (
    prompt: 'Who said “One hour for each line”?',
    choices: ['Mara', 'Jory', 'Elin'],
    answer: 2,
    hint: 'Think back to the kitchen table.',
    why: 'Elin showed her daughter how to read the map.',
    source: 0,
  ),
  (
    prompt: 'Which detail shows Jory chose to wait?',
    choices: ['Past his watch', 'The stone steps', 'The rising water'],
    answer: 0,
    hint: 'Look for the clue about time.',
    why: 'His watch had already ended. He was free to go.',
    source: 1,
  ),
];

class QuizSession extends ChangeNotifier {
  int step = 0;
  final missed = <int>[];
  int? choice;
  bool finished = false;
  int review = 0;
  bool showed = false;
  bool get reviewed => review >= missed.length;
  QuizCard get card => quiz[step];
  QuizCard get reviewing => quiz[missed[review]];
  int get score => quiz.length - missed.length;
  bool get correct => choice == card.answer;
  void answer(int i) {
    if (finished || correct) return;
    choice = i;
    if (!correct && !missed.contains(step)) missed.add(step);
    notifyListeners();
  }

  void next() {
    if (!correct || finished) return;
    if (step == quiz.length - 1) {
      finished = true;
    } else {
      step++;
      choice = null;
    }
    notifyListeners();
  }

  void reveal() {
    showed = true;
    notifyListeners();
  }

  void remember() {
    if (!showed || reviewed) return;
    review++;
    showed = false;
    notifyListeners();
  }

  void reset() {
    missed.clear();
    step = review = 0;
    choice = null;
    finished = showed = false;
    notifyListeners();
  }

  /// Only a direct review link seeds a completed example.
  void sample(Destination page) {
    reset();
    if ({
      Destination.sceneHint,
      Destination.sceneHelp,
      Destination.sceneCoach,
      Destination.sceneResult,
      Destination.sceneReview,
    }.contains(page)) {
      answer(0);
    }
    if (page == Destination.sceneFeedback) answer(card.answer);
    if (page == Destination.scenePortraits || page == Destination.sceneClue) {
      answer(card.answer);
      next();
      if (page == Destination.sceneClue) {
        answer(card.answer);
        next();
      }
    }
    if (page == Destination.sceneResult || page == Destination.sceneReview) {
      while (!finished) {
        answer(card.answer);
        next();
      }
    }
  }
}
