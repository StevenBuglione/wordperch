abstract final class LiveCopy {
  static const backToNow = 'Back to now';
  static const whatIf = 'What if';
  static String reading(int chapter) => 'Reading chapter $chapter';
  static String chapter(int chapter) => 'Chapter $chapter';
  static String readingOf(String agent) => '$agent’s reading';
  static String next(String words) => 'Next: $words';
}
