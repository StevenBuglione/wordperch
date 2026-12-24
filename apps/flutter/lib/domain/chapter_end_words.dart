class ChapterEndWords {
  const ChapterEndWords();
  String get stopAsking => 'Stop asking';
  String get stopped => 'No more questions like this.';
  String get undo => 'Undo';
  String get kept => 'If the book settles it, this comes back.';
  String get marked => 'You highlighted this';
  String get uncover => 'Show the rest';
  String get known => 'I know this';
  String get again => 'Again later';
  String chapter(int n) => 'Chapter $n';
  String covered(String start) => '$start The rest is covered.';
}
