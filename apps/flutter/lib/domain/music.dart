import '../data/api/models.g.dart';

const quietest = .35;
const usualVolume = .5;

bool plays(MusicChoice? choice) =>
    choice != null &&
    choice.kind != MusicChoiceKind.none &&
    choice.source != null &&
    choice.item != null;

MusicChoice? chapterChoice(BookMusic music, String href) =>
    music.chapters.where((own) => own.href == href).firstOrNull?.music;

MusicChoice? musicDue(BookMusic? music, String href) {
  if (music == null || !music.on) return null;
  final choice = chapterChoice(music, href) ?? music.book;
  return plays(choice) ? choice : null;
}

bool sameMusic(MusicChoice? a, MusicChoice? b) => plays(a) && plays(b)
    ? a!.source == b!.source && a.item == b.item
    : !plays(a) && !plays(b);

bool playsElsewhere(MusicCapabilities can, {required bool placed}) =>
    can.controls && (!can.streams || placed);

bool does(MusicCapabilities can, MusicAction action) =>
    can.controls && can.actions.contains(action.wire);

bool listed(MusicCapabilities can, MusicItemKind kind) =>
    can.lists.contains('${kind.wire}s');

double loudness(double chosen, {required bool speaking}) {
  final level = chosen.clamp(0.0, 1.0) * (speaking ? quietest : 1);
  return level * level;
}

String clock(num seconds) {
  final whole = seconds.floor();
  final hours = whole ~/ 3600;
  final minutes = whole ~/ 60 % 60;
  final rest = (whole % 60).toString().padLeft(2, '0');
  return hours == 0
      ? '$minutes:$rest'
      : '$hours:${minutes.toString().padLeft(2, '0')}:$rest';
}
