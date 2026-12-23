abstract final class StageCopy {
  static const here = 'You’re here';
  static const barely = 'Barely named so far';
  static const never = 'Never on the same page so far';
  static const always = 'In every chapter so far';
  static const whatHappens = 'What is happening here?';
  static const whatIf = 'What if';
  static const agentsReading = 'A reading, not the book’s words';
  static const counted = 'Counted from the pages you’ve read';
  static String chapters(int count) =>
      count == 1 ? '1 chapter' : '$count chapters';
  static String read(int count) => 'You’ve read ${chapters(count)}';
  static String some(int some, int read) =>
      'In $some of the $read chapters so far';
  static String together(int count) => 'Together in ${chapters(count)}';
  static String chapter(int number) => 'Chapter $number';
  static String inChapter(int number) => 'What happens in chapter $number?';
  static String tellMe(String name) => 'Tell me about $name';
  static String who(String name) => 'Who is $name?';
  static String what(String name) => 'What about “$name”?';
  static String eachPoint(String size, String many) =>
      'Each point is $size $many';
  static const thousand = 'a thousand';
  static const million = 'a million';
  static const billion = 'a billion';
  static String setTo(String label, String value) => '$label: $value';
}
