import 'package:flutter/foundation.dart';

import '../../data/music_shelf.dart';

enum MusicTrouble {
  missing,
  cannotPlay,
  signIn,
  needsPlace,
  lostPlace,
  busyPlace,
  gone,
  silent,
}

abstract class MusicPlayer extends ChangeNotifier {
  MusicPlayer(this.shelf, this.source);
  final MusicShelf shelf;
  final MusicSource source;

  MusicChoice? opened;
  MusicItem? track;
  MusicTrouble? trouble;
  double? seconds, length;
  bool waiting = false;

  bool get sounding;
  bool get skips;
  bool get seeks;
  bool get lowers;
  double? get volume;
  void setVolume(double level);
  void speak({required bool on});
  Future<void> play(MusicChoice choice);
  Future<void> pause();
  Future<void> next();
  Future<void> seek(double to);

  bool closed = false;
  void changed() {
    if (!closed) notifyListeners();
  }

  void close();

  @override
  void dispose() {
    closed = true;
    close();
    super.dispose();
  }
}
