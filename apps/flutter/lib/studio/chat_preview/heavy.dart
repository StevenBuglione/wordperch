import '../../data/api.dart' show Json;

enum HeavyShape { book, loose, gone, bare }

const goneBook = (id: 'gone', title: 'The Salt Road');
const _aboutBook = <(String, String)>[
  (
    'Who is Mara',
    'Mara draws the harbour charts her father can no longer see well enough to finish. She is the first to notice the gate.',
  ),
  (
    'Recap',
    'Mara reaches the crossing before high tide and finds the drawer empty. Jory says he never had a key, and the old map shows a bridge that is not there.',
  ),
  (
    'The second key',
    'Most likely Jory. He is the only person seen near the gate before Mara finds the drawer empty.',
  ),
  ('Map', 'It is the first thing in the story that turns out to be wrong.'),
  (
    'Who is Jory',
    'The ferryman’s nephew. He knows the river better than he admits, and he is careful never to say who taught him.',
  ),
  (
    'Recap',
    'So far the gate has opened twice, both times at night, and nobody will say who was on the bank.',
  ),
  (
    'What does “slack water” mean',
    'The short pause between tides, when the river stands still.',
  ),
  (
    'Why the keeper lies about the lower gate, and what the harbour log says instead',
    'The log has the gate shut at nine. The keeper says ten. That missing hour is when the boat went out, and three people have a reason to hide it from her.',
  ),
  ('Tides', 'Twice a day, about fifty minutes later each time.'),
  (
    'Is the ferryman on her side',
    'He helps her twice and lies to her once. The lie is about her mother, not the gate.',
  ),
  (
    'Chapter 1',
    'Mara crosses at dusk with the unfinished chart. The bridge on the old map is missing.',
  ),
  (
    'Who is who so far',
    'Mara, who draws. Jory, who rows. The keeper, who counts boats. Her mother, who drew the first map and left.',
  ),
];

const _loose = <(String, String, String)>[
  (
    'Ask',
    'What to read next',
    'Something short with a strong voice. After Rain is on your shelf and takes about four hours.',
  ),
  (
    'Ask',
    'Hi',
    'Hello. Ask me about a book on your shelf, or about anything you are reading.',
  ),
  (
    'Explain',
    'Unreliable narrator',
    'A storyteller whose account you have reason to doubt, because they are wrong, hiding something or fooling themselves.',
  ),
  (
    'Ask',
    'Reading more when I’m tired',
    'Stop at an interesting line instead of the end of a chapter. Ten pages you want to return to beat thirty you have to push through.',
  ),
  ('Ask', 'New conversation', ''),
  (
    'Ask',
    'Books like Middlemarch',
    'Try The Mill on the Floss first. It has the same patience with people who are getting something wrong.',
  ),
  (
    'Explain',
    'Free indirect style',
    'The narrator slips into a character’s own words without quotation marks, so you hear the thought and the teller at once.',
  ),
  ('Ask', 'Hi', 'Hello again.'),
  (
    'Ask',
    'Keeping track of a mystery',
    'Write down three short lists as you go: what you know, what you suspect, and the one detail that would change your mind.',
  ),
  (
    'Ask',
    'How long is Bleak House',
    'About 360,000 words. At your pace that is around twenty-four hours of reading.',
  ),
  (
    'Explain',
    'Epistolary',
    'Told in letters, diaries or other documents. Dracula and The Moonstone both work this way.',
  ),
  ('Ask', 'Test', 'I’m here.'),
  (
    'Ask',
    'A good order for the Brontës, starting with the shortest and ending with Villette',
    'Agnes Grey, then Wuthering Heights, Jane Eyre, The Tenant of Wildfell Hall, Shirley and Villette.',
  ),
  (
    'Ask',
    'Poems for a train',
    'Edward Thomas, Christina Rossetti and a little Emily Dickinson. Each is over before the next stop.',
  ),
  (
    'Explain',
    'In medias res',
    'Starting in the middle of things. The Odyssey opens with the hero already ten years late.',
  ),
  (
    'Ask',
    'Remembering names',
    'Give each person one object. You will forget a cousin’s name long before you forget her red umbrella.',
  ),
  ('Ask', 'Voice test', 'I can hear you.'),
];

const _hour = 60, _day = 24 * _hour;

List<Json> heavyRows(HeavyShape shape, int now) {
  final midnight = DateTime.fromMillisecondsSinceEpoch(now);
  final today = midnight.hour * _hour + midnight.minute;
  int minutes(int at, int first) => at == 0
      ? first
      : at < 34
      ? today + _day + 90 + at * 23
      : today + (at - 31) * _day - 200;
  final book = switch (shape) {
    HeavyShape.gone => goneBook,
    HeavyShape.bare => (id: 'letters', title: 'Letters from the Low Country'),
    _ => (id: 'test', title: 'The River Gate'),
  };
  Json row(
    String id,
    String title,
    String said,
    int ago, {
    String mode = 'Ask',
    ({String id, String title})? about,
  }) => {
    'id': id,
    'title': title,
    'mode': mode.toLowerCase(),
    'book': ?about?.id,
    'bookTitle': ?about?.title,
    'createdAt': now - ago * 60000,
    'updatedAt': now - ago * 60000,
    'preview': said.isEmpty ? mode : '$mode · $said',
    'messages': said.isEmpty ? 0 : 2,
  };
  return [
    for (var i = 0; i < 47; i++)
      row(
        'heavy-$i',
        _aboutBook[i % _aboutBook.length].$1,
        _aboutBook[i % _aboutBook.length].$2,
        minutes(
          i,
          shape == HeavyShape.loose ? today + _day + 70 : 12,
        ).clamp(0, 10 * _day),
        about: book,
      ),
    for (final (i, (mode, title, said)) in _loose.indexed)
      row(
        'loose-$i',
        title,
        said,
        i == 0
            ? (shape == HeavyShape.loose ? 6 : 55)
            : i < 12
            ? today + _day + 101 + i * 61
            : today + (i - 9) * _day,
        mode: mode,
      ),
    row(
      'lamp',
      'Is the keeper telling the truth',
      'Not all of it. She says the lamp was lit at nine, but the harbour log in chapter 1 has it dark until midnight.',
      today + 2 * _day + 300,
      about: (id: 'v1', title: 'The Last Light'),
    ),
  ];
}
