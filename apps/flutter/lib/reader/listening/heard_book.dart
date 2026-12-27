import 'package:flutter/foundation.dart';

import '../../data/catalog.dart';
import '../../domain/narration.dart';
import '../chapter_name.dart';
import '../i18n/language.dart';
import '../music/reading_music.dart';

typedef HeardTime = ({
  double share,
  Duration gone,
  Duration left,
  Duration whole,
});
typedef HeardChapter = ({int number, String? name, Duration? length});
typedef HeardElsewhere = ({
  bool begun,
  String? device,
  DateTime? at,
  int? chapter,
  Duration? gone,
});

enum HeardMoves { sentences, seconds }

enum HeardRefusal { protected, unreadable, format }

mixin HeardBook implements Listenable {
  String get id;
  Future<Uint8List?> cover(int size) async => null;
  String get title;
  String? get author;
  String? get readBy => null;
  String? get about => null;
  CatalogBook? get shelved => null;
  CatalogBook? get written => switch (shelved?.recording) {
    final copy? when !copy.alone => shelved,
    _ => null,
  };
  int? get year => null;
  Duration? get bookLength => null;
  String? chapterIn(ReaderStrings words);
  String? shortIn(ReaderStrings words) => switch (chapterHere) {
    final here? when here < chapters.length => shortChapter(
      words,
      chapters[here].number,
      chapters[here].name,
    ),
    _ => chapterIn(words),
  };

  bool get playing;
  bool get canPause;
  bool get preparing;
  bool get keepsPlaying => canPause;
  bool get renewing => false;
  String? get error;
  HeardRefusal? get refusal => null;
  String? get format => null;
  int get leftOut => 0;
  int get unheard => 0;
  bool playsChapter(int index) => true;

  void toggle();
  void pause();

  HeardMoves get moves;
  int get backBy => 15;
  int get aheadBy => 15;
  void skip(int sign);
  void jump(double seconds);

  Object get stretch;
  Object get moment;
  HeardTime? timeAt([double? share]);
  void seek(double share);
  Duration? get leftInBook => null;

  List<HeardChapter> get chapters => const [];
  int? get chapterHere => null;
  Future<void> goToChapter(int index) async {}

  double get rate;
  List<double> get rates => listenRates;
  void chooseRate(double next);

  int get sleep;
  List<int> get timers => listenTimers;
  void setTimer(int choice);

  HeardElsewhere? get elsewhere => null;
  Future<void> startAgain() => goToChapter(0);
  Future<void> goThere() async {}
  Future<void> goBack() async {}
  void stayHere() {}
  Future<bool> save();

  ReadingMusic? get music;
  void dispose();
}

extension HeardAloud on HeardBook {
  String clock(Duration time) => spokenClock(time, rate);

  String timeLabel(double share) => switch (timeAt(share)) {
    final time? => '${clock(time.gone)} / ${clock(time.whole)}',
    null => '',
  };
}
