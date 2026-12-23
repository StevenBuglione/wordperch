import 'package:flutter/foundation.dart';

import 'art.dart';

typedef Track = ({String title, int seconds});

@immutable
class Music {
  const Music(this.title, this.tracks, {this.artist, this.year, this.art});
  final String title;
  final String? artist;
  final int? year;
  final Art? art;
  final List<Track> tracks;

  int get minutes => (tracks.fold(0, (sum, t) => sum + t.seconds) / 60).round();
}

const slowHarbour = Music(
  'Slow Harbour',
  [
    (title: 'Low water', seconds: 254),
    (title: 'Ropes', seconds: 198),
    (title: 'The night pilot', seconds: 341),
    (title: 'Slack tide', seconds: 287),
    (title: 'A lamp on the far bank', seconds: 312),
    (title: 'Fog signal', seconds: 226),
    (title: 'Homeward', seconds: 379),
  ],
  artist: 'Anna Vale',
  year: 2023,
  art: Art.harbour,
);
const paperLanterns = Music(
  'Paper Lanterns',
  [
    (title: 'First light', seconds: 243),
    (title: 'Folding', seconds: 187),
    (title: 'Wick', seconds: 221),
    (title: 'The street below', seconds: 304),
    (title: 'Lanterns', seconds: 345),
    (title: 'Two rooms', seconds: 198),
    (title: 'Ash and gold', seconds: 262),
    (title: 'Going home slowly', seconds: 411),
  ],
  artist: 'The Quiet Hours',
  year: 2021,
  art: Art.lanterns,
);
const northRoom = Music(
  'North Room',
  [(title: 'Morning, north room', seconds: 266)],
  artist: 'Tobias Reed',
  year: 2020,
  art: Art.window,
);
const rainOnGlass = Music(
  'Rain on Glass',
  [(title: 'Harbour rain', seconds: 418)],
  artist: 'Ilse Marn',
  year: 2024,
  art: Art.rain,
);
const smallHours = Music(
  'Small Hours',
  [(title: 'Three o’clock', seconds: 276)],
  artist: 'Jonah Pell',
  year: 2019,
  art: Art.moon,
);
const mossAndStone = Music(
  'Moss & Stone',
  [(title: 'Moss', seconds: 233)],
  artist: 'Fern Holloway',
  year: 2022,
  art: Art.moss,
);
const winterFerry = Music(
  'Winter Ferry',
  [(title: 'Crossing', seconds: 351)],
  artist: 'Anna Vale',
  year: 2018,
  art: Art.ferry,
);
const fieldNotes = Music(
  'Field Notes',
  [(title: 'Hedgerow', seconds: 201)],
  artist: 'Marlow Quartet',
  year: 2020,
  art: Art.field,
);
const untitledTape = Music('Kitchen tape 4', [
  (title: 'Kitchen tape 4', seconds: 0),
]);

const albums = [
  slowHarbour,
  paperLanterns,
  northRoom,
  rainOnGlass,
  smallHours,
  mossAndStone,
  winterFerry,
  fieldNotes,
];
const playlists = [
  (title: 'Quiet evenings', count: 24, of: [smallHours, northRoom]),
  (title: 'Harbour evenings', count: 16, of: [slowHarbour, winterFerry]),
  (title: 'Sunday', count: 31, of: [mossAndStone, fieldNotes]),
];
const bookChapters = [
  'The crossing',
  'The map room',
  'The last ferry',
  'What the tide left',
  'A key without a door',
  'Jory’s account',
  'High water',
  'The far bank',
  'Lamps out',
  'The river gate',
];

enum ChapterChoice { book, music, silence }

typedef ChapterMusic = ({ChapterChoice choice, Music? music});

const phonePlace = 'This phone';
const places = [
  (name: phonePlace, busy: false),
  (name: 'Kitchen', busy: false),
  (name: 'Living room', busy: true),
  (name: 'Study', busy: false),
];

class MusicState extends ChangeNotifier {
  MusicState({
    this.music = slowHarbour,
    this.empty = false,
    this.owner = false,
    this.sparse = false,
    this.lost = false,
    this.place = phonePlace,
    Map<int, ChapterMusic>? chapters,
  }) : chapters = {...?chapters};

  Music? music;
  final bool empty, owner, sparse;
  bool on = true, playing = true, lost;
  double volume = .42;
  String place;
  final Map<int, ChapterMusic> chapters;

  void change(VoidCallback edit) {
    edit();
    notifyListeners();
  }
}

String clock(int seconds) =>
    '${seconds ~/ 60}:${(seconds % 60).toString().padLeft(2, '0')}';
