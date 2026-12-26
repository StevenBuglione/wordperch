import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/audiobooks.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';
import 'package:wordperch_playground/speech/music_output.dart';

class _SignedIn extends http.BaseClient {
  _SignedIn(this.cookie);
  final String cookie;
  final _inner = http.Client();

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) {
    request.headers.addAll({'Cookie': cookie, 'Origin': request.url.origin});
    return _inner.send(request);
  }

  @override
  void close() => _inner.close();
}

class _Ear implements MusicOutput {
  final heard = <Uint8List>[];
  bool playing = false;
  double at = 0;
  @override
  final adjusts = true;
  @override
  void Function(MusicSignal signal)? onSignal;
  @override
  void Function(double seconds, double? length)? onPlace;
  @override
  void Function(double seconds)? onSeek;

  void hear(double seconds) => onPlace?.call(at = seconds, null);

  @override
  Future<bool> othersPlaying() async => false;
  @override
  Future<bool> load(MusicSound sound) async {
    final (:length, :type) = await sound.open();
    expect(type, startsWith('audio/'));
    final bytes = BytesBuilder();
    while (bytes.length < length) {
      bytes.add(await sound.read(bytes.length, 60000));
    }
    heard.add(bytes.takeBytes());
    at = 0;
    return true;
  }

  @override
  void play() => playing = true;
  @override
  void pause() => playing = false;
  @override
  void seek(double seconds) => at = seconds;
  @override
  void volume(double level) {}
  @override
  void rate(double times) {}
  @override
  void clear() => playing = false;
  @override
  void show(MusicShown? shown) {}
  @override
  void dispose() => playing = false;
}

Future<void> _until(bool Function() ready, String what) async {
  for (var i = 0; !ready(); i++) {
    if (i == 200) fail('Waited too long for $what');
    await Future<void>.delayed(const Duration(milliseconds: 50));
  }
}

void main() {
  final env = Platform.environment;
  final server = Uri.parse(env['WORDPERCH_PROBE_SERVER'] ?? '');
  final id = env['WORDPERCH_PROBE_AUDIOBOOK'] ?? '';
  final reader = env['WORDPERCH_PROBE_READER'] ?? '';
  final file = File(env['WORDPERCH_PROBE_FILE'] ?? '');

  Future<(RecordedBook, _Ear)> open(String cookies, {bool tv = false}) async {
    final ear = _Ear();
    final api = Api(
      server,
      client: _SignedIn(cookies),
      isDisplay: tv,
      device: Future.value(const {
        'X-WordPerch-Device-Name': 'Kitchen%20phone',
      }),
    );
    final look = await ReadingSettings.open(
      null,
      read: (_) async => {},
      write: (_) async {},
    );
    final shelf = AudiobookShelf(api, reader);
    return (await RecordedBook.open(shelf, id, look, output: ear), ear);
  }

  test('a phone and a TV play one audiobook from a real server', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    HttpOverrides.global = null;
    expect(server.host, '127.0.0.1');
    final (phone, ear) = await open(env['WORDPERCH_PROBE_COOKIES'] ?? '');
    final whole = await file.readAsBytes();
    expect(phone.chapters.length, 6);
    expect(phone.leftInBook, isNotNull);

    phone.toggle();
    await _until(() => ear.playing, 'the first file');
    expect(ear.heard.single, whole);
    ear.hear(3);
    ear.onSignal?.call(MusicSignal.ended);
    await _until(() => ear.heard.length == 2, 'the second file');
    expect(phone.chapterHere, 3);
    await phone.goToChapter(1);
    await _until(() => ear.heard.length == 3 && ear.playing, 'a jump back');
    expect(ear.at, 4);
    expect(await phone.save(), isTrue);

    final (tv, screen) = await open(env['WORDPERCH_PROBE_TV'] ?? '', tv: true);
    expect((tv.chapterHere, tv.timeAt()?.gone), (1, Duration.zero));
    tv.toggle();
    await _until(() => screen.playing, 'the TV');
    await tv.goToChapter(4);
    await _until(() => screen.heard.length == 2, 'the TV’s second file');
    expect(await tv.save(), isTrue);

    expect(phone.playing, isFalse);
    phone.toggle();
    expect(tv.playing, isFalse);
    ear.hear(5);
    expect(await phone.save(), isFalse);
    expect(phone.elsewhere?.device, 'Living room');
    expect((phone.playing, phone.chapterHere), (true, 1));
    await phone.goThere();
    expect((phone.elsewhere, phone.chapterHere), (null, 4));
    await _until(() => ear.heard.length == 4 && ear.playing, 'the TV’s place');
    await phone.goToChapter(5);
    expect(await phone.save(), isTrue);

    expect(await tv.save(), isTrue);
    screen.hear(6);
    expect(await tv.save(), isTrue);
    phone.dispose();
    tv.dispose();
  }, timeout: const Timeout(Duration(minutes: 2)));
}
