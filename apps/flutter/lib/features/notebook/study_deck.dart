import 'note.dart';

class StudyCard {
  StudyCard(this.page, this.question, this.answer);
  final Note page;
  String question, answer;
}

enum ReviewStep { recall, answer, source, explain, history }

class StudyDeck {
  StudyDeck(Note first, Note second, {bool shared = false}) {
    due.addAll([
      StudyCard(
        first,
        shared
            ? 'Why did Jory stay at the gate?'
            : 'What did Jory choose to do?',
        shared
            ? 'He stayed past his watch, keeping his promise to Mara.'
            : 'He stayed past his watch without being asked.',
      ),
      StudyCard(
        second,
        'What do Elin’s marks measure?',
        shared
            ? 'Elin’s marks count the hours left before the crossing closes.'
            : second.body.text,
      ),
    ]);
  }
  final due = <StudyCard>[];
  final history = <({String question, bool remembered})>[];
  StudyCard? current;
  ReviewStep step = ReviewStep.recall;
  void begin([StudyCard? selected]) {
    current = selected ?? due.firstOrNull;
    step = ReviewStep.recall;
  }

  StudyCard save(Note note, String question, String answer) {
    final item = StudyCard(note, question.trim(), answer.trim());
    due.insert(0, item);
    return item;
  }

  void rate(bool remembered) {
    final card = current;
    if (card == null) return;
    history.insert(0, (question: card.question, remembered: remembered));
    due.remove(card);
    if (!remembered) due.add(card);
    current = null;
    step = ReviewStep.history;
  }
}
