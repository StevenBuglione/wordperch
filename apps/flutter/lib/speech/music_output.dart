import 'dart:typed_data';

enum MusicSignal {
  ended,
  failed,
  waiting,
  sounding,
  interrupted,
  resumed,
  unplugged,
  lost,
  play,
  pause,
  toggle,
  next,
  back,
  ahead,
}

typedef MusicShown = ({
  String title,
  String? artist,
  Uint8List? cover,
  bool playing,
  bool more,
  double seconds,
  double? length,
  String next,
  String play,
  String pause,
  String heading,
  String? back,
  String? ahead,
});

typedef KnowsSound = Future<bool?> Function(String type);
typedef OpensSound = Future<bool> Function(MusicSound sound);

abstract interface class MusicSound {
  Uri get address;
  Future<({int length, String type})> open();
  Future<Uint8List> read(int from, int count);
  void close();
}

class LastShown {
  static const _drift = 2.0;
  final _since = Stopwatch();
  MusicShown? _last;

  bool get any => _last != null;
  void forget() => _last = null;

  bool newCover(MusicShown next) => !identical(_last?.cover, next.cover);

  bool same(MusicShown next) => switch (_last) {
    null => false,
    final last =>
      last.title == next.title &&
          last.artist == next.artist &&
          identical(last.cover, next.cover) &&
          last.playing == next.playing &&
          last.more == next.more &&
          last.length == next.length &&
          (last.seconds +
                      (last.playing ? _since.elapsedMilliseconds / 1000 : 0) -
                      next.seconds)
                  .abs() <
              _drift,
  };

  void keep(MusicShown next) {
    _last = next;
    _since
      ..reset()
      ..start();
  }
}

abstract interface class OutsideControls {
  set onSignal(void Function(MusicSignal signal)? heard);
  set onSeek(void Function(double seconds)? asked);
  void show(MusicShown? shown);
  void dispose();
}

abstract interface class MusicOutput implements OutsideControls {
  bool get adjusts;
  set onPlace(void Function(double seconds, double? length)? heard);
  Future<bool> othersPlaying();
  Future<bool> load(MusicSound sound);
  void play();
  void pause();
  void seek(double seconds);
  void volume(double level);
  void rate(double times);
  void clear();
}
