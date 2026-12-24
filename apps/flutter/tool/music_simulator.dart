import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/calls.g.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show MusicItemKind, PluginFolderChoice;
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/marketplace.dart';
import 'package:wordperch_playground/domain/music.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/music/phone_player.dart';
import 'package:wordperch_playground/reader/music/reading_music.dart';
import 'package:wordperch_playground/reader/now_playing.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';

const _patience = Duration(seconds: 30);
final _facts = _start();
final _desk = Directory(_facts['desk']!);

Map<String, String> _start() {
  final told = DynamicLibrary.process()
      .lookupFunction<Pointer<Uint8> Function(), Pointer<Uint8> Function()>(
        'wordperch_music_simulator',
      )();
  var length = 0;
  while (told[length] != 0) {
    length++;
  }
  final facts = jsonDecode(utf8.decode(told.asTypedList(length)));
  return (facts as Map).cast<String, String>();
}

class _SignedIn extends http.BaseClient {
  final _inner = http.Client();

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) {
    request.headers.addAll({
      'Cookie': _facts['cookies']!,
      'Origin': request.url.origin,
    });
    return _inner.send(request);
  }

  @override
  void close() => _inner.close();
}

Future<void> _doing(String what) =>
    File('${_desk.path}/doing').writeAsString(what);

Future<void> _until(FutureOr<bool> Function() ready, String what) async {
  await _doing('waiting for $what');
  final waited = Stopwatch()..start();
  while (!await ready()) {
    if (waited.elapsed > _patience) throw StateError('No $what');
    await Future<void>.delayed(const Duration(milliseconds: 50));
  }
}

Future<void> _show(String step, [Map<String, Object?> facts = const {}]) async {
  final note = File('${_desk.path}/$step.part');
  await note.writeAsString(jsonEncode(facts));
  await note.rename('${_desk.path}/$step.json');
  await _until(File('${_desk.path}/$step.ok').exists, 'answer to $step');
}

Future<void> _offer(Api api, Object? me) async {
  final calls = ApiCalls(api);
  const files = 'wordperch-music-files';
  if ((await calls.getAdminMusic()).sources.isEmpty) {
    final shop = PluginShop(api);
    final offers = (await shop.browse()).items;
    await shop.get(offers.singleWhere((item) => item.id == files));
    await _until(
      () async => (await calls.getAdminMusic()).sources.isNotEmpty,
      'music plugin',
    );
    await calls.addAdminPluginFolder(
      id: files,
      body: const PluginFolderChoice(directory: 'Sound'),
    );
  }
  await _until(() async {
    final folder = (await calls.getAdminPluginFolders(
      id: files,
    )).folders.single;
    return folder.lookedAt != null && folder.waiting == 0;
  }, 'folder that was read');
  await api.call(
    Operation.setAdminMusicReaders,
    path: {'source': files},
    body: {
      'readers': [me],
    },
  );
}

class _Check {
  _Check(this.context, this.api, this.session, this.book);
  final BuildContext context;
  final Api api;
  final LibrarySession session;
  final CatalogBook book;
  late ReadingSession r;
  late ReadingMusic music;

  PhonePlayer get player => music.player! as PhonePlayer;

  Future<void> read() async {
    await _doing('opening the book');
    r = await ReadingSession.open(api, session.reader.id, book.id, null);
    music = ReadingMusic(
      session,
      r,
      book.id,
      words: (next: 'Next', play: 'Play', pause: 'Pause', heading: 'Music'),
    );
  }

  Future<void> show(String step) => _show(step, {
    'title': player.track?.title,
    'level': loudness(player.volume!, speaking: r.speaking.value),
  });

  Future<void> choose() async {
    await _until(() => music.choices.music != null, 'choices for the book');
    final source = session.music.sources.single;
    final lists = await session.music.shelf.of(
      source.id,
      MusicItemKind.playlist,
    );
    await _doing('choosing music');
    await music.choices.use(
      source,
      lists.items.firstWhere((list) => list.title == 'Long'),
    );
    await sounding();
  }

  Future<void> sounding() =>
      _until(() => player.sounding && !player.waiting, 'music');

  Future<void> listen() async {
    final listen = ListenController(r);
    listen.showOutside(
      () => NowPlaying(listen, book, (_) => 'A chapter', () async => null),
    );
    listen.toggle();
    await _until(() => r.speaking.value, 'reading aloud');
    await show('listening');
    listen.pause();
    await show('listened');
    listen.dispose();
    await show('closed-listen');
  }

  Future<void> call(String step, Future<void> Function() during) async {
    final audio = voiceAudio(context);
    audio.play(Uint8List(24000 * 2 * 60), () {});
    await _show(step);
    await during();
    await audio.release();
  }

  Future<void> run() async {
    await read();
    await choose();
    await show('playing');
    music.pause();
    await show('paused');
    music.play();
    await show('resumed');
    final first = player.track?.title;
    music.next();
    await _until(() => player.track?.title != first, 'next track');
    await sounding();
    await show('next');
    await listen();
    await show('interruption');
    await call('call', () async {});
    await show('after-call');
    await call('second-call', () async {
      r.dispose();
      await _show('left-in-call');
    });
    await _show('hung-up');
    await read();
    await _until(() => music.player is PhonePlayer, 'player');
    await sounding();
    await show('again');
    r.dispose();
    await _show('left');
  }
}

Future<void> _run(BuildContext context) async {
  try {
    final api = Api(Uri.parse(_facts['server']!), client: _SignedIn());
    await _doing('signing in');
    final me = await api.get(Operation.currentOwner);
    await _offer(api, me['id']);
    final session = LibrarySession(
      Access(api, browser: false),
      ReaderIdentity.fromJson(me),
    );
    await _doing('finding the book');
    final book = await Catalog(api).book(_facts['book']!);
    if (!context.mounted) return;
    await _Check(context, api, session, book).run();
  } on Object catch (e, at) {
    await File('${_desk.path}/failed').writeAsString('$e\n$at');
  }
}

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  final page = GlobalKey();
  runApp(ColoredBox(key: page, color: const Color(0xff101014)));
  WidgetsBinding.instance.addPostFrameCallback(
    (_) => unawaited(_run(page.currentContext!)),
  );
}
