import 'package:collection/collection.dart';

import '../../books.dart';
import '../../catalog/samples.dart';
import 'reading_list.dart';

const tracks = [
  ['The lighthouse', 'Open water', 'Night crossing'],
  ['Departure', 'Into the wind', 'Touchdown'],
  ['Fresh snow', 'Tree line', 'The last thaw'],
  ['Hidden tracks', 'B sides', 'Second listen'],
  ['Midnight train', 'The night shift', 'Last orders'],
  ['First light', 'Signals', 'A pale blue dot'],
];
String durationLabel(int m) => m < 60
    ? '$m min'
    : m % 60 == 0
    ? '${m ~/ 60}h'
    : '${m ~/ 60}h ${m % 60}m';

class Edition {
  Edition(this.id, this.reading, {this.audio = false, this.episode = 0});
  final int id, episode;
  final bool audio;
  final ReadingList reading;
  Book get book => books[id];
  Recording get recording => recordings[id];
  String get name => audio ? recording.title : book.title;
  String get summary => audio ? recording.summary : book.summary;
  bool get podcast => audio && id >= 3;
  List<String> get parts => audio
      ? tracks[id]
      : id == 0
      ? chapters
      : const [];
  List<int> get minutes => audio
      ? recording.minutes
      : id == 0
      ? durations
      : const [];
  String get credit =>
      audio ? recording.byline.split('   ').first : book.author;
  String get facts => [
    if (audio)
      podcast ? 'Podcast' : 'Audiobook'
    else ...[
      book.genre,
      book.year.toString(),
    ],
    if (podcast)
      '${parts.length} episodes'
    else if (minutes.isNotEmpty)
      durationLabel(minutes.sum),
  ].join('    ·    ');
  int? get current => audio
      ? episode
      : id == 0 && reading.started(id)
      ? reading.at(id).chapter
      : null;
  String get kind => podcast ? 'Episode' : 'Chapter';
  String get partLabel =>
      current == null ? '' : '$kind ${current! + 1}   ·   ${parts[current!]}';
  String get primary => audio
      ? 'Play'
      : reading.finished(id)
      ? 'Read again'
      : reading.started(id)
      ? 'Resume'
      : 'Read';
  int? get left => current == null || audio
      ? null
      : current == 6
      ? 12
      : minutes.skip(current!).sum;
  String length(int i) {
    if (audio) return durationLabel(minutes[i]);
    final time = i == 6 && current == 6
        ? '12 min remaining'
        : durationLabel(minutes[i]);
    return !audio && current != null && i >= 5 && i <= current!
        ? '$time  ·  1 note'
        : time;
  }

  List<int> get known => [
    if (!audio && id == 0) ...[
      if ((current ?? 0) >= 2) 0,
      if ((current ?? 0) >= 6) 1,
      if ((current ?? 0) >= 2) 2,
    ],
  ];
}
