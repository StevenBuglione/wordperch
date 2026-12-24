class CatchUpWords {
  const CatchUpWords();
  String chapter(int n) => 'Chapter $n';
  String away(int chapter, String away) =>
      away.isEmpty ? 'Chapter $chapter' : 'Chapter $chapter · $away ago';
  String stopped(int chapter) => 'You stopped in Chapter $chapter';
  String ago(String away) => '$away ago';
  String get ask => 'Catch me up';
  String about({required bool ideas}) => ideas
      ? 'Where you are, what to have in mind and what’s still open'
      : 'Where you are, who’s in this scene and what’s still open';
  String aboutPlain({required bool marked}) => marked
      ? 'The last lines you read and what you highlighted'
      : 'The last lines you read';
  String get open => 'Still open';
  String get present => 'In this scene';
  String get ideas => 'Good to have in mind';
  String get path => 'How you got here';
  String get lastRead => 'The last lines you read';
  String get marked => 'You highlighted';
  String get noted => 'You wrote';
  String get behind => 'You’ve read';
  String get talk => 'Talk me back in';
  String get tryFirst => 'Let me try first';
  String get testMe => 'Test me';
  String get testAbout => 'Four questions, only up to your page';
  String get readOn => 'Read on';
  String get leaf => 'Before you read on';
  String elsewhere(String device, int chapter) =>
      'Go to Chapter $chapter, from your $device';
}
