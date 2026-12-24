import 'facts.dart';

typedef HomeWords = ({
  String title,
  String note,
  String? action,
  String? later,
});

HomeWords homeWords(HomeFacts facts) => switch (facts.state) {
  HomeState.fine => (
    title: 'Everything’s fine',
    note: facts.late
        ? 'Backed up last night. The next one is tonight.'
        : 'Backed up last night at 3:10.',
    action: null,
    later: null,
  ),
  HomeState.update => (
    title: 'A new version is here',
    note:
        'WordPerch ${facts.newer}. Your server is fine as it is, so there’s '
        'no hurry.',
    action: 'See what’s new',
    later: 'Not now',
  ),
  HomeState.trouble => (
    title: 'The last backup didn’t finish',
    note:
        'If the server broke today, everyone’s newest notes and reading '
        'places would be lost.',
    action: 'Back up now',
    later: 'Not now',
  ),
  HomeState.fresh => (
    title: 'Your server is ready',
    note: 'All it needs now is something to read.',
    action: 'Add your books',
    later: 'I’m done setting up',
  ),
};

String peopleWords(HomeFacts facts) => [
  facts.people.length == 1
      ? 'Just you so far'
      : counted(facts.people.length, 'person', 'people'),
  if (facts.invited.isNotEmpty) '${facts.invited.length} invited',
].join(', ');

String libraryWords(HomeFacts facts) =>
    facts.books == 0 ? 'No books yet' : counted(facts.books, 'book', 'books');

String backupWords(HomeFacts facts) => switch (facts.state) {
  HomeState.trouble => 'Last one: Thursday night',
  _ when !facts.backedUp => 'The first is tonight',
  _ => 'Last night at 3:10',
};

String pluginWords(HomeFacts facts) => facts.gifts.isEmpty
    ? 'None yet'
    : counted(facts.gifts.length, 'plugin', 'plugins');

String updateWords(HomeFacts facts) =>
    facts.newer == null ? 'Up to date' : '${facts.newer} is here';

String problemWords(HomeFacts facts) =>
    facts.problems == 0 ? 'None in two weeks' : '${facts.problems}';

String birdWords(HomeFacts facts) => switch (facts.state) {
  HomeState.update => 'The bird holds a letter in its beak.',
  HomeState.trouble => 'The bird is looking at you.',
  _ when facts.late => 'The bird is asleep on its book. It’s night.',
  _ => 'The bird is sitting on its book.',
};
