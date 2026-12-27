import '../i18n/language.dart';

final _chapter = RegExp(r'^Chapter (\d+)$');
final _first = RegExp(r'^Where does (.+) first appear\?$');

extension BookLines on ReaderStrings {
  String placed(String label) => switch (_chapter.firstMatch(label)?[1]) {
    final chapter? => readerPlaceChapter(chapter),
    _ => label == 'From the book' ? studyAsksFromBook : label,
  };

  String asking(String line) => switch (_first.firstMatch(line)?[1]) {
    final name? => studyAsksFirstAppears(name),
    _ => switch (line) {
      'What is the text asking someone to do?' => studyAsksDirection,
      'There’s no earlier passage here. What does this one establish?' =>
        studyAsksFirst,
      'Which actions can you see? What would you need to know to explain them?' =>
        studyAsksActions,
      'What does the passage tell you, and what does it leave unexplained?' =>
        studyAsksUnexplained,
      'What changes between these passages?' => studyAsksChanges,
      'What does this passage establish?' => studyAsksEstablishes,
      'Which word is most important to the meaning of this passage?' =>
        studyAsksWord,
      'Whose perspective do these words suggest?' => studyAsksPerspective,
      'Which detail supports the main idea here?' => studyAsksSupports,
      'How would you put these words in your own words?' => studyAsksOwnWords,
      'What image do these words bring to mind?' => studyAsksImage,
      'Which detail in this passage matters most?' => studyAsksDetail,
      _ => line,
    },
  };
}
