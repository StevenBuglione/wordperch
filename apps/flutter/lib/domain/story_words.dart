class StoryWords {
  const StoryWords();
  String chapter(int n) => 'Chapter $n';
  String chapters(int from, int to) =>
      from == to ? 'Chapter $from' : 'Chapters $from to $to';
  String since(String away, int from, int to) =>
      [if (away.isNotEmpty) 'Since $away', chapters(from, to)].join(' · ');
  String stopped(int n, String away) =>
      ['You stopped in Chapter $n', if (away.isNotEmpty) away].join(' · ');
  String askFrom(int n) => 'One question from Chapter $n';
  String get keepReading => 'Keep reading';
  String get here => 'You are here';
  String get more => 'Tell me more';
  String get marked => 'You highlighted this';
  String get who => 'Who’s who';
  String get ideas => 'Ideas and people';
  String asOf(int n) => 'As far as you’ve read, Chapter $n';
  String met(StoryMet kind, int n) => switch (kind) {
    StoryMet.person => 'First seen in Chapter $n',
    StoryMet.idea => 'First comes up in Chapter $n',
  };
  static const _places = ['1st', '2nd', '3rd', '4th', '5th', '6th', '7th'];
  String putAt(int place) => 'You put it ${_places[place.clamp(0, 6)]}';
  String chose(String words) => 'You chose: $words';
  String get check => 'Check';
  String get next => 'Next';
  String get done => 'Done';
  String get close => 'Close';
  String get yes => 'That’s it';
  String get no => 'Not quite';
  String get stayed => 'See what stayed with you';
  String remind(int count) =>
      'Bring ${count == 1 ? 'this' : 'these'} back in a few days';
  String get again => 'Worth another look';
  String get allStayed => 'It all stayed with you';
  String get someStayed => 'Most of it stayed with you';
  String get fewStayed => 'A good time to look back';
  String get stillWriting => 'Still writing the rest';
  String get bookOnly => 'In the book’s own words';
  String get dragHere => 'Slide to the chapter';
  String get yours => 'Yours';
  String get said => 'You covered';
  String get missed => 'Left out';
  String get speak => 'Say it in your own words';
  String get typeInstead => 'Type instead';
  String get writeHere => 'In your own words';
  String of(int n, int total) => '$n of $total';
  String moment(String title, int chapter) => '$title, Chapter $chapter';
  String far(int chapters, {required bool later}) {
    final amount = chapters == 1 ? 'One chapter' : '$chapters chapters';
    return '$amount ${later ? 'later' : 'earlier'} than you placed it';
  }
}

enum StoryMet { person, idea }
