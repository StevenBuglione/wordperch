import 'package:flutter/foundation.dart';

import '../../data/reading_settings.dart';
import 'desk.dart';
import 'reading_music.dart';

mixin ScoredBook implements Listenable {
  String get musicEdition;
  List<MusicChapter> get musicChapters;
  String get href;
  ValueNotifier<bool> get speaking;
  ReadingSettings get look;
  bool get showsItself => false;
  set music(ReadingMusic? music);
}
