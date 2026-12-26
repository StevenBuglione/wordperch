import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/music/phone_player.dart';
import 'package:wordperch_playground/reader/music/reading_music.dart';
import 'package:wordperch_playground/reader/music/remote_player.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/speech/live_voice.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/music/replies.dart';

final picture = base64Decode(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
);

Uint8List tone({int seconds = 1, int rate = 8000, double pitch = 440}) {
  final samples = seconds * rate;
  final bytes = ByteData(44 + samples * 2);
  void words(int at, String text) {
    for (var i = 0; i < text.length; i++) {
      bytes.setUint8(at + i, text.codeUnitAt(i));
    }
  }

  words(0, 'RIFF');
  bytes.setUint32(4, 36 + samples * 2, Endian.little);
  words(8, 'WAVEfmt ');
  bytes
    ..setUint32(16, 16, Endian.little)
    ..setUint16(20, 1, Endian.little)
    ..setUint16(22, 1, Endian.little)
    ..setUint32(24, rate, Endian.little)
    ..setUint32(28, rate * 2, Endian.little)
    ..setUint16(32, 2, Endian.little)
    ..setUint16(34, 16, Endian.little);
  words(36, 'data');
  bytes.setUint32(40, samples * 2, Endian.little);
  for (var i = 0; i < samples; i++) {
    bytes.setInt16(
      44 + i * 2,
      (math.sin(2 * math.pi * pitch * i / rate) * 8000).round(),
      Endian.little,
    );
  }
  return bytes.buffer.asUint8List();
}

class FakeOutput implements MusicOutput {
  final log = <String>[];
  final sounds = <Uri>[];
  bool others = false, plays = true, playing = false, disposed = false;
  double level = 1;
  MusicShown? shown;
  ApiFailure? refuses;
  @override
  bool adjusts = true;
  @override
  void Function(MusicSignal signal)? onSignal;
  @override
  void Function(double seconds, double? length)? onPlace;
  @override
  void Function(double seconds)? onSeek;

  String? get song => sounds.lastOrNull?.pathSegments.reversed.elementAt(1);
  void signal(MusicSignal signal) => onSignal?.call(signal);

  @override
  Future<bool> othersPlaying() async => others;
  @override
  Future<bool> load(MusicSound sound) async {
    if (refuses case final failure?) throw failure;
    sounds.add(sound.address);
    playing = false;
    return plays;
  }

  @override
  void play() {
    playing = true;
    log.add('play');
  }

  @override
  void pause() {
    playing = false;
    log.add('pause');
  }

  @override
  void seek(double seconds) => log.add('seek $seconds');
  @override
  void volume(double level) => this.level = level;
  @override
  void rate(double times) => log.add('rate $times');
  @override
  void clear() {
    playing = false;
    log.add('clear');
  }

  @override
  void show(MusicShown? shown) => this.shown = shown;
  @override
  void dispose() {
    disposed = true;
    playing = false;
  }
}

class MusicRig {
  MusicRig._(this.t, this.replies, this.api, this.session, this.r);
  final WidgetTester t;
  final RecordedMusic replies;
  final Api api;
  final LibrarySession session;
  final ReadingSession r;
  final outputs = <FakeOutput>[];
  late final ReadingMusic music;
  bool others = false;

  FakeOutput get output => outputs.last;
  bool get heard => outputs.any((o) => o.playing && o.level > 0);

  static Future<MusicRig> open(
    WidgetTester t, {
    String? step,
    bool screenReader = false,
    bool others = false,
    Future<void> Function()? unlocked,
    http.Response? Function(String path, http.Request request)? instead,
    void Function(RecordedMusic replies)? before,
  }) async {
    final replies = RecordedMusic(step: step)..instead = instead;
    before?.call(replies);
    final library = StudioLibrary('standard', music: replies);
    final api = library.open(tv: false);
    final session = LibrarySession(
      Access(api, browser: false),
      ReaderIdentity.fromJson({'id': 'u', 'name': 'A reader', 'role': 'USER'}),
    );
    final r = await ReadingSession.open(api, 'u', 'test', null);
    final rig = MusicRig._(t, replies, api, session, r)..others = others;
    session.music.makeOutput = () {
      final output = FakeOutput()..others = rig.others;
      rig.outputs.add(output);
      return output;
    };
    rig.music = ReadingMusic(
      session,
      r,
      'test',
      words: (next: 'Next', play: 'Play', pause: 'Pause', heading: 'Music'),
      screenReader: screenReader,
      unlocked: unlocked,
    );
    addTearDown(rig.close);
    await rig.settle();
    return rig;
  }

  Future<void> settle([Duration time = const Duration(seconds: 3)]) async {
    for (var i = 0; i < 6; i++) {
      await t.pump(Duration.zero);
    }
    for (var i = 0; i < time.inMilliseconds ~/ 100; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
  }

  Future<void> chapter(int index) async {
    await r.load(index, 0);
    await settle(const Duration(seconds: 5));
  }

  PhonePlayer get phone => music.player! as PhonePlayer;
  RemotePlayer get remote => music.player! as RemotePlayer;

  bool _closed = false;
  void leave() {
    if (_closed) return;
    _closed = true;
    r.dispose();
  }

  Future<void> close() async {
    leave();
    session.dispose();
    api.close();
    liveVoice.value = false;
  }
}

class RecordedMusic extends SampleMusic {
  RecordedMusic({super.step, super.owner});
  final asked = <String>[];
  http.Response? Function(String path, http.Request request)? instead;

  @override
  Future<http.Response?> reply(String path, http.Request request) async {
    if (path.contains('music')) {
      asked.add(
        '${request.method} $path${request.body.isEmpty ? '' : ' ${request.body}'}',
      );
    }
    if (instead?.call(path, request) case final answer?) return answer;
    if (path.endsWith('/artwork') && path.startsWith('me/music/')) {
      return http.Response.bytes(picture, 200);
    }
    return super.reply(path, request);
  }

  Iterable<String> get commands => asked.where(
    (line) => line.startsWith('POST') && line.contains('/player'),
  );
}
