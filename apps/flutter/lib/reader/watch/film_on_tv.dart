import 'package:flutter/foundation.dart';

import '../../data/api/models.g.dart';
import '../../data/watching.dart';

class FilmOnTv {
  const FilmOnTv(this.watching, {required this.resume});
  final Watching watching;
  final VoidCallback resume;

  static const _tracks = 24, _name = 80;

  static List<RemoteTrack> _told(List<FilmTrack> tracks) => [
    for (final one in tracks.take(_tracks))
      RemoteTrack(
        id: one.id,
        name_: switch (one.name) {
          final name? when name.length > _name => name.substring(0, _name),
          final name => name,
        },
        language: one.language,
        forced: one.forced ? true : null,
        sounds: one.sounds ? true : null,
      ),
  ];

  bool get plays => watching.playing || watching.state == FilmState.waiting;

  RemoteFilm? get told {
    final card = watching.card, player = watching.player;
    if (card == null || watching.trouble != null) return null;
    return RemoteFilm(
      work: card.work,
      title: card.title,
      series: card.within?.title,
      trailer: watching.trailer,
      positionMs: watching.at.inMilliseconds,
      durationMs: watching.length?.inMilliseconds,
      sounds: _told(player.sounds),
      subtitles: _told(player.subtitles),
      sound: player.sound,
      subtitle: player.subtitle,
    );
  }

  Future<void> does(String word, String rest) async {
    switch (word) {
      case 'play' when watching.over && watching.next != null:
        await watching.playNext();
      case 'play':
        resume();
      case 'next' when watching.next != null:
        await watching.playNext();
      case 'pause' || 'settle':
        watching.stayHere();
        await watching.pause();
        await watching.report();
      case 'back':
        await watching.step(-1);
      case 'forward':
        await watching.step(1);
      case 'seek':
        await watching.goTo(Duration(seconds: int.parse(rest)));
      case 'sound':
        await watching.player.chooseSound(rest);
      case 'subtitles':
        await watching.player.chooseSubtitles(rest == 'off' ? null : rest);
    }
  }
}
