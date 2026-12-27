import '../data/api/models.g.dart';

const _unbreakable = 16;

String heldTogether(HelperWord word) =>
    word.turn != null && word.text.length < _unbreakable
    ? word.text.replaceAll(' ', '\u00a0')
    : word.text;

String sentenceWords(HelperSentence sentence) =>
    sentence.words.map((word) => word.text).join();

HelperTurn? lostWord(Iterable<HelperSentence> sentences) => sentences
    .expand((sentence) => sentence.words)
    .map((word) => word.turn)
    .where((turn) => turn?.lost ?? false)
    .firstOrNull;

List<HelperChange> changedTo(
  List<HelperChange> before,
  String place,
  String value,
) => [
  ...before.lastOrNull?.place == place
      ? before.take(before.length - 1)
      : before,
  HelperChange(place: place, value: value),
];

(int, int) clockOf(String value) {
  final parts = value.split(':').map(int.tryParse).toList();
  return switch (parts) {
    [final int hour, final int minute] => (hour, minute),
    _ => (9, 0),
  };
}

String clockValue(DateTime time) =>
    '${'${time.hour}'.padLeft(2, '0')}:${'${time.minute}'.padLeft(2, '0')}';
