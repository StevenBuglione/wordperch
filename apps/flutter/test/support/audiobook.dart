import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/audiobooks.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';
import 'package:wordperch_playground/speech/music_output.dart';

import 'music.dart';

Json file(int bytes, int? length) => {
  'mediaType': 'audio/mpeg',
  'bytes': bytes,
  'lengthMs': ?length,
};

Json chapter(int part, int start, {String? title, int? end}) => {
  'title': ?title,
  'part': part,
  'startMs': start,
  'endMs': ?end,
};

class AudiobookServer {
  AudiobookServer({this.display = false});
  final bool display;
  String version = 'v1', state = 'ready';
  String id = 'night-ferry', title = 'The Night Ferry';
  List<Json> parts = [file(1000, 60000), file(2000, 40000)];
  List<Json> chapters = [
    chapter(0, 0, title: 'The Pier'),
    chapter(0, 30000),
    chapter(1, 0, title: 'The Crossing'),
  ];
  Json? place;
  int? began;
  final marked = <({String? at, bool finished})>[];
  int leftOut = 0;
  bool away = false, losesReply = false, hidesDetails = false, renews = false;
  final saves = <http.Request>[];
  final asked = <({int part, int from, int to})>[];
  int breaksAfter = -1;
  Future<void>? slow, unheard;
  String reader = 'alice';
  String? refusal;
  String tag = '"one"';

  Uint8List sound(int part) => Uint8List.fromList([
    for (var i = 0; i < (parts[part]['bytes'] as int); i++)
      (i * 7 + part + tag.length) % 256,
  ]);

  http.Response _part(http.Request request, int part) {
    if (renews) return _json({'code': 'audiobook_changed'}, 409);
    if (breaksAfter == 0) throw http.ClientException('broken');
    breaksAfter--;
    final span = RegExp(
      r'bytes=(\d+)-(\d+)',
    ).firstMatch(request.headers['range'] ?? request.headers['Range'] ?? '')!;
    final whole = sound(part);
    final from = int.parse(span[1]!);
    final to = math.min(int.parse(span[2]!), whole.length - 1);
    asked.add((part: part, from: from, to: to));
    return http.Response.bytes(
      whole.sublist(from, to + 1),
      206,
      headers: {
        'content-range': 'bytes $from-$to/${whole.length}',
        'content-type': 'audio/mpeg',
        'etag': tag,
      },
    );
  }

  final _receipts = <String, Json>{};

  late final api = Api(
    Uri.parse('https://library.example'),
    client: MockClient(answer),
    isDisplay: display,
    device: Future.value(const {'X-WordPerch-Device-Name': 'Kitchen%20phone'}),
  );
  late final shelf = AudiobookShelf(api, 'alice');

  void elsewhere(int part, int at, {String? device = 'Living room TV'}) =>
      place = {
        'part': part,
        'atMs': at,
        'revision': place == null
            ? math.max(began ?? 1, 1)
            : (place!['revision'] as int) + 1,
        'savedAt': 1700000000,
        'savedBy': ?device,
      };

  Json get book => {
    'id': id,
    'library': 'folder-1',
    'title': title,
    'authors': ['Mara Ellison'],
    'narrator': 'Jonah Reed',
    'state': state,
    'cover': false,
    'addedAt': 1700000000,
    'place': ?place,
  };

  void startAgain({int part = 0, int at = 0}) {
    elsewhere(part, at);
    began = place!['revision'] as int;
  }

  void startOver() {
    began = ((place?['revision'] as int?) ?? 0) + 1;
    place = null;
  }

  Map<String, String> get _said => {
    if (began case final began?) 'wordperch-reading-began': '$began',
  };

  http.Response _json(Object body, [int status = 200]) => http.Response.bytes(
    utf8.encode(jsonEncode(body)),
    status,
    headers: _said,
  );

  Future<http.Response> answer(http.Request request) async {
    if (away) throw http.ClientException('away');
    final path = request.url.pathSegments;
    if (path.last == id) {
      if (hidesDetails) return http.Response('', 503);
      return _json({
        'audiobook': book,
        'about': 'A crossing by night.',
        'year': 1998,
        'leftOut': leftOut,
        'version': version,
        'parts': parts,
        'chapters': chapters,
      });
    }
    if (int.tryParse(path.last) case final part?) {
      await slow;
      return _part(request, part);
    }
    if (path.last == 'marks') {
      marked.add((
        at: request.headers['WordPerch-Finished-At'],
        finished: (jsonDecode(request.body) as Json)['finished'] as bool,
      ));
      return _json(const <String, Object>{});
    }
    if (path.last == 'me') {
      return _json({
        'id': reader,
        'role': 'reader',
        'name': reader,
        'permissions': <String, bool>{},
      });
    }
    if (path.last != 'place' || refusal != null) {
      return refusal == null
          ? http.Response('', 404)
          : _json({'code': refusal}, 404);
    }
    if (request.method == 'GET') {
      return place == null
          ? http.Response('', 204, headers: _said)
          : _json(place!);
    }
    saves.add(request);
    await unheard;
    final body = jsonDecode(request.body) as Json;
    final key = request.headers['Idempotency-Key'];
    if (_receipts[key] case final before?) return _json(before);
    if (body['version'] != version) {
      return _json({'code': 'audiobook_changed'}, 409);
    }
    final known = (place?['revision'] as int?) ?? 0;
    final expected = display
        ? body['expectedRevision'] as int? ?? 0
        : int.parse(request.headers['If-Match']?.replaceAll('"', '') ?? '0');
    final reading = int.tryParse(
      request.headers['WordPerch-Reading-Began'] ?? '',
    );
    final over = began != null && reading != null && reading < began!;
    final stale = expected != known || over;
    if (!stale) {
      elsewhere(
        body['part'] as int,
        body['atMs'] as int,
        device: display ? 'Living room TV' : body['device'] as String?,
      );
      if (began != null && request.headers['WordPerch-New-Reading'] == 'true') {
        began = place!['revision'] as int;
      }
      if (key != null) _receipts[key] = place!;
    }
    if (losesReply) {
      losesReply = false;
      throw http.ClientException('lost');
    }
    if (display) return _json({'saved': !stale, 'place': ?place});
    return stale
        ? _json({'code': 'checkpoint_changed', 'current': ?place}, 412)
        : _json(place!);
  }
}

class Ear extends FakeOutput {
  double at = 0;
  bool loads = true;

  void hear(double seconds, {double? length}) {
    at = seconds;
    onPlace?.call(seconds, length);
  }

  int get part => int.parse(sounds.last.pathSegments.last);
  @override
  Future<bool> load(MusicSound sound) async {
    at = 0;
    final ready = await super.load(sound);
    return loads && ready;
  }

  @override
  void seek(double seconds) {
    at = seconds;
    super.seek(seconds);
  }
}

Future<ReadingSettings> plainSettings([Map<String, String>? kept]) =>
    ReadingSettings.open(
      null,
      read: (_) async => {...?kept},
      write: (_) async {},
    );

Future<(RecordedBook, Ear)> openRecording(AudiobookServer server) async {
  final ear = Ear();
  final book = await RecordedBook.open(
    server.shelf,
    'night-ferry',
    await plainSettings(),
    output: ear,
  );
  return (book, ear);
}
