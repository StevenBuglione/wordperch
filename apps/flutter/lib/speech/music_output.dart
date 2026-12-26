import 'dart:typed_data';

enum MusicSignal {
  ended,
  failed,
  waiting,
  sounding,
  interrupted,
  resumed,
  unplugged,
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

abstract interface class MusicSound {
  Uri get address;
  Future<({int length, String type})> open();
  Future<Uint8List> read(int from, int count);
  void close();
}

abstract interface class MusicOutput {
  bool get adjusts;
  set onSignal(void Function(MusicSignal signal)? heard);
  set onPlace(void Function(double seconds, double? length)? heard);
  set onSeek(void Function(double seconds)? asked);
  Future<bool> othersPlaying();
  Future<bool> load(MusicSound sound);
  void play();
  void pause();
  void seek(double seconds);
  void volume(double level);
  void rate(double times);
  void clear();
  void show(MusicShown? shown);
  void dispose();
}
