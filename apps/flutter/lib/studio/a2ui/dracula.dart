Map<String, Object?> _person(
  String id,
  String name,
  String role,
  int since, {
  bool dark = false,
  int? gone,
  String? short,
}) => {
  'id': id,
  'name': name,
  'role': role,
  'since': since,
  'dark': dark,
  'gone': ?gone,
  'short': ?short,
};

Map<String, Object?> _bond(
  String from,
  String to,
  String label,
  String kind,
  int since,
) => {'from': from, 'to': to, 'label': label, 'kind': kind, 'since': since};

Map<String, Object?> _stop(
  String name,
  double lat,
  double lon,
  int chapter,
  String note, {
  bool via = false,
  bool left = false,
  bool sea = false,
}) => {
  'name': name,
  'lat': lat,
  'lon': lon,
  'chapter': chapter,
  'note': note,
  'via': via,
  'left': left,
  'sea': sea,
};

Map<String, Object?> _beat(
  int chapter,
  double level,
  String title,
  String note,
) => {'chapter': chapter, 'level': level, 'title': title, 'note': note};

const draculaPlace = 13;
const draculaTotal = 27;

final draculaPeople = [
  _person(
    'jonathan',
    'Jonathan Harker',
    'A young solicitor sent abroad to close a sale',
    1,
  ),
  _person(
    'dracula',
    'The Count',
    'The host in the castle, and the buyer',
    1,
    dark: true,
    short: 'The Count',
  ),
  _person(
    'mina',
    'Mina Murray',
    'A schoolmistress who writes everything down',
    5,
  ),
  _person(
    'lucy',
    'Lucy Westenra',
    'Mina’s closest friend, loved by nearly everyone',
    5,
    gone: 12,
  ),
  _person(
    'seward',
    'Dr. Seward',
    'Runs the asylum. Keeps his diary on a phonograph',
    5,
    short: 'Seward',
  ),
  _person(
    'arthur',
    'Arthur Holmwood',
    'Engaged to Lucy, later Lord Godalming',
    5,
  ),
  _person(
    'quincey',
    'Quincey Morris',
    'A Texan who proposed to Lucy the same day',
    5,
  ),
  _person(
    'renfield',
    'Renfield',
    'Seward’s patient, waiting for his “Master”',
    6,
  ),
  _person(
    'helsing',
    'Van Helsing',
    'The Dutch professor who suspects the truth',
    9,
    short: 'Van Helsing',
  ),
];

final draculaBonds = [
  _bond('jonathan', 'dracula', 'Prisoner', 'danger', 2),
  _bond('jonathan', 'mina', 'Engaged', 'love', 5),
  _bond('mina', 'lucy', 'Best friends', 'care', 5),
  _bond('arthur', 'lucy', 'Engaged', 'love', 5),
  _bond('seward', 'lucy', 'Refused suitor', 'care', 5),
  _bond('quincey', 'lucy', 'Refused suitor', 'care', 5),
  _bond('seward', 'arthur', 'Old friends', 'trust', 5),
  _bond('quincey', 'arthur', 'Old friends', 'trust', 5),
  _bond('seward', 'renfield', 'Doctor', 'trust', 6),
  _bond('dracula', 'lucy', 'Preys on her', 'danger', 8),
  _bond('dracula', 'renfield', 'Master', 'danger', 8),
  _bond('helsing', 'seward', 'Old teacher', 'trust', 9),
  _bond('helsing', 'lucy', 'Trying to save her', 'care', 9),
];

final draculaStops = [
  _stop('Munich', 48.14, 11.58, 1, 'Harker leaves on May 1', left: true),
  _stop('Budapest', 47.5, 19.04, 1, 'The last of the West, he thinks'),
  _stop('Bistritz', 47.13, 24.5, 1, 'The innkeeper begs him not to go'),
  _stop('The castle', 46.6, 26.1, 2, 'The door locks behind him'),
  _stop(
    'Varna',
    43.2,
    27.9,
    7,
    'Boxes of earth go aboard the Demeter',
    left: true,
  ),
  _stop('', 40.4, 26.2, 7, '', via: true, sea: true),
  _stop('', 36.1, 22.8, 7, '', via: true, sea: true),
  _stop('', 37.0, 11.4, 7, '', via: true, sea: true),
  _stop('Gibraltar', 35.95, -5.6, 7, 'The crew are going missing', sea: true),
  _stop('', 43.6, -10.2, 7, '', via: true, sea: true),
  _stop('', 50.2, -1.4, 7, '', via: true, sea: true),
  _stop(
    'Whitby',
    54.49,
    -.61,
    7,
    'The ship runs ashore with a dead man at the wheel',
    sea: true,
  ),
  _stop('London', 51.5, -.12, 10, 'Lucy is failing, and nobody knows why'),
];

final draculaBeats = [
  _beat(
    1,
    .34,
    'The road to Borgo',
    'Every passenger crosses themselves when they hear where Jonathan is going.',
  ),
  _beat(
    2,
    .52,
    'No reflection',
    'Jonathan shaves, and the Count isn’t in the mirror.',
  ),
  _beat(
    3,
    .78,
    'The three women',
    'He falls asleep in the wrong room of the castle.',
  ),
  _beat(
    4,
    .88,
    'The last entry',
    'He decides to climb down the wall rather than wait.',
  ),
  _beat(
    5,
    .12,
    'Three proposals',
    'A bright chapter of letters. Lucy is asked three times in one day.',
  ),
  _beat(
    6,
    .28,
    'Whitby summer',
    'Mina and Lucy sit among the graves above the harbour.',
  ),
  _beat(
    7,
    .82,
    'The Demeter',
    'A storm, a silent ship, and a great dog that leaps ashore.',
  ),
  _beat(
    8,
    .66,
    'Sleepwalking',
    'Mina finds Lucy on the cliff at night, with something bent over her.',
  ),
  _beat(
    9,
    .42,
    'A wedding in Budapest',
    'Jonathan is alive. He hands Mina his journal, sealed.',
  ),
  _beat(
    10,
    .7,
    'Blood',
    'Van Helsing arrives and sees two marks on Lucy’s throat.',
  ),
  _beat(
    11,
    .8,
    'Garlic flowers',
    'The protection works, until someone tidies it away.',
  ),
  _beat(12, .96, 'The longest night', 'Four transfusions weren’t enough.'),
  _beat(
    13,
    .74,
    'In Piccadilly',
    'Jonathan sees a face in the crowd and turns white.',
  ),
  _beat(27, .5, '', ''),
];

const draculaNames = [
  'The road to Borgo',
  'No reflection',
  'The three women',
  'The last entry',
  'Three proposals',
  'Whitby summer',
  'The Demeter',
  'Sleepwalking',
  'A wedding in Budapest',
  'Blood',
  'Garlic flowers',
  'The longest night',
  'In Piccadilly',
];
