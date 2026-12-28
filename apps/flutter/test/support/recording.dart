import 'package:flutter/foundation.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/listening/heard_book.dart';
import 'package:wordperch_playground/reader/music/reading_music.dart';

class Recording extends ChangeNotifier with HeardBook {
  Recording({
    this.length = const Duration(minutes: 30),
    this.stops = true,
    this.names = const [],
    this.jacket,
    this.title = 'The Night Ferry',
    this.author = 'Mara Ellison',
    this.leftInBook,
    this.chapterHere,
  });
  final List<String?> names;
  final Uint8List? jacket;
  @override
  String? about;
  @override
  int? year;
  @override
  Duration? bookLength;
  @override
  final Duration? leftInBook;
  @override
  int? chapterHere;
  @override
  Future<Uint8List?> cover(int size) async => jacket;
  @override
  List<HeardChapter> get chapters => [
    for (final (i, name) in names.indexed)
      (number: i + 1, name: name, length: Duration(minutes: 24 + 9 * (i % 3))),
  ];
  @override
  Future<void> goToChapter(int index) async {
    chapterHere = index;
    notifyListeners();
  }

  Duration? length;
  final bool stops;
  Duration at = const Duration(minutes: 12);
  final asked = <Object>[];

  @override
  String get id => 'night-ferry';
  @override
  final String title;
  @override
  final String? author;
  @override
  String? get readBy => 'Jonah Reed';
  @override
  String? chapterIn(ReaderStrings words) => switch (chapterHere) {
    final here? => recordedName(words, names[here], here, names.length),
    null => words.libraryChapter(3),
  };
  @override
  bool playing = false;
  @override
  bool get canPause => playing;
  @override
  bool get preparing => false;
  @override
  bool renewing = false;
  @override
  String? get error => null;
  @override
  void toggle() {
    playing = !playing;
    notifyListeners();
  }

  void renew({required bool on}) {
    renewing = on;
    notifyListeners();
  }

  @override
  void pause() {
    playing = false;
    notifyListeners();
  }

  @override
  HeardMoves get moves => HeardMoves.seconds;
  @override
  void skip(int sign) => asked.add(sign);
  @override
  void jump(double seconds) => asked.add(seconds);
  @override
  Object get stretch => 3;
  @override
  Object get moment => at;
  @override
  HeardTime? timeAt([double? share]) {
    final whole = length;
    if (whole == null) return null;
    final gone = share == null ? at : whole * share;
    return (
      share: gone.inMicroseconds / whole.inMicroseconds,
      gone: gone,
      left: whole - gone,
      whole: whole,
    );
  }

  @override
  void seek(double share) => asked.add(share);
  @override
  double rate = 1;
  @override
  List<double> get rates => const [.8, 1, 1.2, 1.5, 1.8, 2, 2.5, 3];
  @override
  void chooseRate(double next) {
    rate = next;
    notifyListeners();
  }

  @override
  int sleep = 0;
  @override
  List<int> get timers => stops ? super.timers : const [0, 15, 30, 60];
  @override
  void setTimer(int choice) => sleep = choice;
  @override
  Future<bool> save() async {
    saves++;
    return true;
  }

  int saves = 0;
  @override
  HeardRefusal? refusal;
  @override
  int leftOut = 0;
  @override
  HeardElsewhere? elsewhere;
  @override
  Future<void> goThere() async {
    asked.add('there');
    elsewhere = null;
    notifyListeners();
  }

  @override
  void stayHere() {
    asked.add('here');
    elsewhere = null;
    notifyListeners();
  }

  @override
  Future<void> goBack() async {
    asked.add('back');
    notifyListeners();
  }

  @override
  CatalogBook? written;
  @override
  CatalogBook? shelved;

  void furtherOn(
    String? device, {
    int? chapter,
    Duration? gone,
    DateTime? at,
    bool begun = false,
  }) {
    elsewhere = (
      begun: begun,
      device: device,
      at: at ?? DateTime(2026),
      chapter: chapter,
      gone: gone,
    );
    notifyListeners();
  }

  bool gone = false;
  @override
  void dispose() {
    gone = true;
    super.dispose();
  }

  @override
  ReadingMusic? get music => null;
}
