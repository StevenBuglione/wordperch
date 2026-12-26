import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/calls.g.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show PluginFolderChoice;
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/marketplace.dart';
import 'package:wordperch_playground/data/music_shelf.dart';
import 'package:wordperch_playground/domain/music.dart';
import 'package:wordperch_playground/domain/wire_values.dart';
import 'package:wordperch_playground/reader/music/desk.dart';
import 'package:wordperch_playground/reader/music/phone_player.dart';
import 'package:wordperch_playground/reader/music/player.dart';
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
  final types = <String>[];
  bool playing = false;
  @override
  final adjusts = true;
  @override
  void Function(MusicSignal signal)? onSignal;
  @override
  void Function(double seconds, double? length)? onPlace;
  @override
  void Function(double seconds)? onSeek;

  @override
  Future<bool> othersPlaying() async => false;

  @override
  Future<bool> load(MusicSound sound) async {
    final (:length, :type) = await sound.open();
    final bytes = BytesBuilder();
    while (bytes.length < length) {
      bytes.add(await sound.read(bytes.length, 60000));
    }
    heard.add(bytes.takeBytes());
    types.add(type);
    return true;
  }

  @override
  void play() => playing = true;
  @override
  void pause() => playing = false;
  @override
  void seek(double seconds) {}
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
  final book = env['WORDPERCH_PROBE_BOOK'] ?? '';
  final folder = Directory(env['WORDPERCH_PROBE_MUSIC'] ?? '');

  test(
    'the app chooses and plays the owner’s music from a real server',
    () async {
      expect(server.host, '127.0.0.1');
      final api = Api(
        server,
        client: _SignedIn(env['WORDPERCH_PROBE_COOKIES'] ?? ''),
      );
      final shelf = MusicShelf(api), calls = ApiCalls(api);
      expect(await shelf.sources(), isEmpty);

      final me = (await api.get(Operation.currentOwner))['id'];
      final readers = await api.get(Operation.adminReaders);
      expect(items(readers, 'readers').map((r) => r['id']), contains(me));

      expect((await calls.getAdminMusic()).sources, isEmpty);
      const files = 'wordperch-music-files';
      final shop = PluginShop(api);
      final offer = (await shop.browse()).items.singleWhere(
        (item) => item.id == files,
      );
      await shop.get(offer);
      var admin = await calls.getAdminMusic();
      for (var i = 0; i < 200 && admin.sources.isEmpty; i++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
        admin = await calls.getAdminMusic();
      }
      expect(admin.sources.single.folders?.available, contains('Sound'));
      var given = await calls.addAdminPluginFolder(
        id: files,
        body: const PluginFolderChoice(directory: 'Sound'),
      );
      for (var i = 0; i < 200; i++) {
        final found = given.folders.single;
        if (found.lookedAt != null && found.waiting == 0) break;
        await Future<void>.delayed(const Duration(milliseconds: 50));
        given = await calls.getAdminPluginFolders(id: files);
      }
      expect(given.folders.single.ready, greaterThan(2));
      expect(await shelf.sources(), isEmpty);
      await api.call(
        Operation.setAdminMusicReaders,
        path: {'source': files},
        body: {
          'readers': [me],
        },
      );

      final desk = MusicDesk(shelf, output: _Ear.new);
      await desk.refresh();
      final source = desk.sources.single;
      expect(await desk.elsewhere(source), isFalse);
      final albums = await shelf.of(source.id, MusicItemKind.album);
      final playlists = await shelf.of(source.id, MusicItemKind.playlist);
      final found = await shelf.search(source.id, 'tide');
      expect(albums.items, isNotEmpty);
      expect(playlists.items, isNotEmpty);
      expect(found.items, isNotEmpty);
      final pictures = [
        for (final album in albums.items)
          await shelf.cover(source.id, album.id, 320),
      ];
      expect(pictures.nonNulls, isNotEmpty);

      final edition = await Editions(api).prepare(book);
      final chapters = edition.chapters;
      final choices = desk.choices(book)
        ..reading(edition.id, [
          for (final href in chapters) (href: href, title: null),
        ]);
      await choices.load();
      expect(choices.music?.on, isFalse);
      await choices.use(source, albums.items.first);
      expect(choices.music?.on, isTrue);
      await choices.give({chapters.first}, BookMusicSet.none);
      await choices.load();
      expect(musicDue(choices.music, chapters.first), isNull);
      await choices.give({chapters.first}, BookMusicSet.nothing);
      await choices.load();
      final due = musicDue(choices.music, chapters.first)!;
      expect(due.item, albums.items.first.id);

      final ear = _Ear();
      final player = PhonePlayer(shelf, source, ear);
      await player.play(due);
      expect(player.trouble, isNull);
      expect(ear.playing, isTrue);
      final originals = {
        for (final file in folder.listSync().whereType<File>())
          base64Encode(file.readAsBytesSync()): file.path,
      };
      expect(originals, contains(base64Encode(ear.heard.single)));
      if (player.skips) {
        await player.next();
        await _until(() => ear.heard.length > 1, 'the next track');
        expect(originals, contains(base64Encode(ear.heard.last)));
      }

      await api.call(
        Operation.setAdminMusicReaders,
        path: {'source': files},
        body: {'readers': <String>[]},
      );
      await player.play(
        MusicChoice(
          kind: MusicChoiceKind.track,
          source: source.id,
          item: found.items.first.id,
          available: true,
        ),
      );
      expect(player.trouble, MusicTrouble.gone);
      expect(ear.playing, isFalse);
      expect(await shelf.sources(), isEmpty);
      player.dispose();
      desk.dispose();
      api.close();
    },
    timeout: const Timeout(Duration(seconds: 90)),
  );
}
