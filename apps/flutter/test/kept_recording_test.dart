import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/kept_here.dart';
import 'package:wordperch_playground/data/offline/kept_recordings.dart';
import 'package:wordperch_playground/data/offline/sound_files_host.dart';
import 'package:wordperch_playground/data/offline/sound_keeper.dart';
import 'package:wordperch_playground/domain/app_lock.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';
import 'package:wordperch_playground/speech/music_output.dart';

import 'support/audiobook.dart';
import 'support/kept_sound.dart';

const _id = 'night-ferry';

Json _sent(AudiobookServer server) =>
    jsonDecode(server.saves.last.body) as Json;

List<(String?, Object?)> _heard(AudiobookServer server) => [
  for (final save in server.saves)
    (save.headers['WordPerch-Reader'], (jsonDecode(save.body) as Json)['atMs']),
];

class _Loader extends Ear {
  MusicSound? sound;
  @override
  Future<bool> load(MusicSound sound) async {
    this.sound = sound;
    await sound.open();
    return super.load(sound);
  }
}

Future<(RecordedBook, _Loader)> _open(ListeningPhone phone) async {
  final ear = _Loader();
  final book = await RecordedBook.open(
    phone.downloads.recordings,
    _id,
    await plainSettings(),
    output: ear,
  );
  return (book, ear);
}

void main() {
  void phone(
    String what,
    Future<void> Function(WidgetTester t, AudiobookServer s, ListeningPhone p)
    check,
  ) => testWidgets(what, (t) async {
    final server = AudiobookServer();
    final phone = ListeningPhone(server);
    await check(t, server, phone);
    if (!phone.gone) phone.downloads.dispose();
    await t.pump(const Duration(seconds: 10));
  });

  Future<void> whole(WidgetTester t, ListeningPhone p) async {
    await p.keep();
    await t.pumpAndSettle();
    expect(await p.keeper.kept.whole(_id), isNotNull);
  }

  phone('A recording is listed when all of it is here, and not before', (
    t,
    server,
    p,
  ) async {
    server.breaksAfter = 4;
    await p.keep();
    await t.pump();
    expect(await p.downloads.items(), isEmpty);
    expect(p.keeper.waitsFor(_id), SoundWait.server);
    expect(p.keeper.progress(_id), closeTo(1400 / 3000, .001));
    server.breaksAfter = -1;
    await t.pump(const Duration(seconds: 1));
    await t.pumpAndSettle();
    expect(p.keeper.progress(_id), isNull);
    final kept = (await p.downloads.items()).single;
    expect((kept.book.title, kept.bytes), ('The Night Ferry', 3000));
    expect(
      [for (final one in server.asked) (one.part, one.from)],
      [
        (0, 0),
        (0, 400),
        (0, 800),
        (1, 0),
        (1, 400),
        (1, 800),
        (1, 1200),
        (1, 1600),
      ],
      reason: 'nothing that arrived is asked for twice',
    );
    for (final part in [0, 1]) {
      expect(await p.sounds.read(_id, '$part', 0, 9999), server.sound(part));
    }
  });

  phone('A new start of the app goes on where the last one stopped', (
    t,
    server,
    p,
  ) async {
    server.breaksAfter = 2;
    await p.keep();
    await t.pump();
    p
      ..gone = true
      ..downloads.dispose();
    await t.pump(const Duration(seconds: 2));
    server
      ..breaksAfter = -1
      ..asked.clear();
    final next = ListeningPhone(server, store: p.store, sounds: p.sounds);
    next.downloads.watchPictures(() => 100);
    await t.pumpAndSettle();
    expect((server.asked.first.part, server.asked.first.from), (0, 800));
    expect(await next.keeper.kept.whole(_id), isNotNull);
    next.downloads.dispose();
  });

  phone('A file that was just updated is waited for', (t, server, p) async {
    server.renews = true;
    await p.keep();
    await t.pump(const Duration(seconds: 1));
    expect(p.keeper.waitsFor(_id), SoundWait.server);
    expect(p.keeper.troubleOf(_id), isNull);
    server
      ..renews = false
      ..version = 'v2';
    await t.pump(const Duration(seconds: 30));
    await t.pumpAndSettle();
    expect((await p.keeper.kept.details(_id))?.version, 'v2');
    expect(await p.keeper.kept.whole(_id), isNotNull);
  });

  phone('Mobile data is used only after a yes', (t, server, p) async {
    p.network.free = false;
    await p.keep();
    await t.pumpAndSettle();
    expect(server.asked, isEmpty);
    expect(p.keeper.waitsFor(_id), SoundWait.wifi);
    await p.keeper.allowMetered(_id);
    await t.pumpAndSettle();
    expect(await p.keeper.kept.whole(_id), isNotNull);
  });

  phone('It stops when Wi-Fi is lost and goes on when it is back', (
    t,
    server,
    p,
  ) async {
    p.downloads.watchPictures(() => 100);
    void leave() {
      if ((p.keeper.progress(_id) ?? 0) > .3) p.network.free = false;
    }

    p.keeper.addListener(leave);
    await p.keep();
    await t.pumpAndSettle();
    expect(p.keeper.waitsFor(_id), SoundWait.wifi);
    expect(server.asked.length, lessThan(5));
    p.keeper.removeListener(leave);
    p.network
      ..free = true
      ..changed!();
    await t.pumpAndSettle();
    expect(await p.keeper.kept.whole(_id), isNotNull);
  });

  phone('A file that changes meanwhile is fetched from its start', (
    t,
    server,
    p,
  ) async {
    server.breaksAfter = 2;
    await p.keep();
    await t.pump();
    server
      ..tag = '"another"'
      ..breaksAfter = -1;
    await t.pump(const Duration(seconds: 1));
    await t.pumpAndSettle();
    expect(await p.keeper.kept.whole(_id), isNotNull);
    expect(await p.sounds.read(_id, '0', 0, 9999), server.sound(0));
  });

  phone('Stopping leaves nothing behind', (t, server, p) async {
    server.breaksAfter = 2;
    await p.keep();
    await t.pump();
    await p.keeper.stop(_id);
    await t.pumpAndSettle();
    expect((p.sounds as MemorySounds).kept, isEmpty);
    expect(await p.keeper.kept.all(), isEmpty);
    expect(p.keeper.progress(_id), isNull);
  });

  phone('A full device says so and keeps no part of it', (t, server, p) async {
    (p.sounds as MemorySounds).full = true;
    await p.keep();
    await t.pumpAndSettle();
    expect(p.keeper.troubleOf(_id), SoundTrouble.room);
    expect((p.sounds as MemorySounds).kept, isEmpty);
    expect(await p.keeper.kept.all(), isEmpty);
  });

  phone('Without the server it plays from the device and keeps its place', (
    t,
    server,
    p,
  ) async {
    server.elsewhere(0, 20000);
    await whole(t, p);
    server
      ..away = true
      ..asked.clear();
    final (book, ear) = await _open(p);
    expect(book.here, (part: 0, at: 20000));
    book.toggle();
    await t.pump();
    await t.pump();
    expect(await ear.sound!.read(300, 50), server.sound(0).sublist(300, 350));
    ear
      ..hear(20)
      ..hear(45);
    expect(await book.save(), isTrue);
    book.dispose();
    await t.pumpAndSettle();
    expect(server.asked, isEmpty);
    expect(
      UnsentWork.count({
        for (final MapEntry(:key, :value) in p.store.data.entries) key: ?value,
      }).places,
      1,
    );

    final (again, _) = await _open(p);
    expect(again.here, (part: 0, at: 45000));
    again.dispose();

    server.away = false;
    expect(await p.downloads.sendPlaces(), 1);
    expect((server.place!['atMs'], _sent(server)['version']), (45000, 'v1'));
    expect((await p.keeper.kept.whole(_id))!.waiting, isFalse);
  });

  phone('A place further on elsewhere stays, one behind is saved over', (
    t,
    server,
    p,
  ) async {
    await whole(t, p);
    Future<void> away(double seconds) async {
      server.away = true;
      final (book, ear) = await _open(p);
      book.toggle();
      await t.pump();
      ear.hear(seconds);
      await book.save();
      book.dispose();
      await t.pump();
      server.away = false;
    }

    await away(20);
    server.elsewhere(1, 5000);
    await p.downloads.sendPlaces();
    expect((server.place!['part'], server.place!['atMs']), (1, 5000));
    expect((await p.keeper.kept.whole(_id))!.place, (part: 1, at: 5000));

    server.place = null;
    server.elsewhere(0, 1000);
    await p.keeper.kept.sent(_id, null);
    await away(20);
    server.elsewhere(0, 2000);
    await p.downloads.sendPlaces();
    expect((server.place!['part'], server.place!['atMs']), (0, 20000));
  });

  phone('A save whose answer was lost is not another device', (
    t,
    server,
    p,
  ) async {
    await whole(t, p);
    final (book, ear) = await _open(p);
    book.toggle();
    await t.pump();
    await t.pump();
    ear.hear(55);
    server.losesReply = true;
    expect(await book.save(), isTrue);
    expect(server.place!['atMs'], 55000);
    book.jump(-50);
    await t.pump();
    expect(book.elsewhere, isNull);
    expect(server.place!['atMs'], 5000);
    book.dispose();
  });

  phone('Files that moved on the server keep the place that was not sent', (
    t,
    server,
    p,
  ) async {
    await whole(t, p);
    server.away = true;
    final (book, ear) = await _open(p);
    book.toggle();
    await t.pump();
    ear.hear(25);
    await book.save();
    book.dispose();
    server
      ..away = false
      ..version = 'v2'
      ..parts = [file(500, 9000), ...server.parts];
    await p.downloads.sendPlaces();
    expect((server.place!['part'], server.place!['atMs']), (1, 25000));
  });

  phone('A place that was not sent keeps the recording here', (
    t,
    server,
    p,
  ) async {
    await whole(t, p);
    server.away = true;
    final (book, ear) = await _open(p);
    book.toggle();
    await t.pump();
    ear.hear(12);
    await book.save();
    book.dispose();
    final kept = (await p.downloads.items()).single;
    expect(await p.downloads.remove(kept), 1);
    server.away = false;
    expect(await p.downloads.remove(kept), 0);
    expect(server.place!['atMs'], 12000);
    expect((p.sounds as MemorySounds).kept, isEmpty);
  });

  phone('Another reader of this phone finds none of it', (t, server, p) async {
    await whole(t, p);
    final other = KeptRecordings(p.store, p.sounds, 'bob');
    expect(await other.list(), isEmpty);
    await other.connect();
    expect((p.sounds as MemorySounds).kept, isEmpty);
    expect(await p.keeper.kept.list(), isEmpty);
  });

  phone('Signing out removes a recording at once, but not one with a place '
      'still to send', (t, server, p) async {
    await whole(t, p);
    await p.keeper.kept.stay(_id, (part: 1, at: 5000), 1);
    await KeptHere(server.api, p.reader, p.downloads).leave();
    expect((p.sounds as MemorySounds).kept, isNotEmpty);
    await p.keeper.kept.sent(_id, null);
    await KeptHere(server.api, p.reader, p.downloads).leave();
    expect((p.sounds as MemorySounds).kept, isEmpty);
    expect(await p.keeper.kept.all(), isEmpty);
  });

  phone('A recording waiting to send a place is not shown to another reader', (
    t,
    server,
    p,
  ) async {
    await whole(t, p);
    await p.keeper.kept.stay(_id, (part: 1, at: 5000), 1);
    final other = KeptRecordings(p.store, p.sounds, 'bob');
    for (var look = 0; look < 2; look++) {
      expect(await other.all(), isEmpty);
      expect(await other.details(_id), isNull);
      expect(await other.cover(_id), isNull);
      expect(await other.cover('book-1'), isNull);
      await other.connect();
    }
    expect(await p.keeper.kept.list(), hasLength(1));
  });

  int waiting(ListeningPhone p) => UnsentWork.count({
    for (final MapEntry(:key, :value) in p.store.data.entries) key: ?value,
  }).places;

  phone('A recording this reader may not open goes, and its place is sent once '
      'when it opens again', (t, server, p) async {
    await whole(t, p);
    await p.keeper.kept.stay(_id, (part: 1, at: 5000), 1);
    server.refusal = 'book_not_found';
    for (var look = 0; look < 2; look++) {
      await p.downloads.reached();
      expect(await p.keeper.kept.all(), isEmpty);
      expect((p.sounds as MemorySounds).kept, isEmpty);
      expect(server.saves, isEmpty);
      expect(waiting(p), 1);
    }
    expect(p.store.data.values.join(), isNot(contains('Night Ferry')));

    final next = ListeningPhone(server, store: p.store, sounds: p.sounds);
    server.refusal = null;
    expect(await next.downloads.sendPlaces(), 1);
    expect(await next.downloads.sendPlaces(), 0);
    expect(server.saves, hasLength(1));
    expect((server.place!['part'], server.place!['atMs']), (1, 5000));
    expect(waiting(p), 0);
    next.downloads.dispose();
  });

  for (final withdrawn in [true, false]) {
    phone('A second reader on this phone neither sends nor sees the place that '
        '${withdrawn ? 'waits for a withdrawn book' : 'waits with its book'}, '
        'and the first one sends it on return', (t, server, p) async {
      await whole(t, p);
      await p.keeper.kept.stay(_id, (part: 1, at: 5000), 1);
      if (withdrawn) {
        server.refusal = 'book_not_found';
        await p.downloads.reached();
        server.refusal = null;
      }
      expect(waiting(p), 1);

      Future<ListeningPhone> signIn(String reader) async {
        server.reader = reader;
        final now = ListeningPhone(
          server,
          store: p.store,
          sounds: p.sounds,
          reader: reader,
        );
        await now.keeper.kept.connect();
        await now.downloads.books.connect();
        await now.downloads.reached();
        return now;
      }

      final before = server.place;
      server.place = null;
      final second = await signIn('bob');
      expect(await second.downloads.stored(), isEmpty);
      final shelf = second.downloads.recordings;
      expect(await shelf.earlier(await shelf.details(_id)), isNull);
      final (book, ear) = await _open(second);
      expect((book.here.part, book.here.at), (0, 0));
      expect(server.saves, isEmpty);
      book.toggle();
      await t.pump();
      ear.hear(3);
      await book.save();
      book.dispose();
      expect(await second.downloads.sendPlaces(), 0);
      expect(_heard(server), [('bob', 3000)]);
      expect(waiting(p), 1);
      second.downloads.dispose();

      server
        ..place = before
        ..saves.clear();
      final first = await signIn('alice');
      expect(_heard(server), [('alice', 5000)]);
      expect((server.place!['part'], server.place!['atMs']), (1, 5000));
      expect(await first.downloads.sendPlaces(), 0);
      expect(server.saves, hasLength(1));
      expect(waiting(p), 0);
      first.downloads.dispose();
    });
  }

  phone('A place left behind gives way to one further on, and follows a file '
      'that moved', (t, server, p) async {
    Future<void> leave() async {
      server.refusal = null;
      await whole(t, p);
      await p.keeper.kept.stay(_id, (part: 0, at: 20000), 1);
      server.refusal = 'book_not_found';
      await p.downloads.reached();
      server.refusal = null;
    }

    await leave();
    server
      ..place = null
      ..elsewhere(1, 5000)
      ..elsewhere(1, 6000);
    await p.downloads.sendPlaces();
    expect(server.saves, isEmpty);
    expect(server.place!['atMs'], 6000);
    expect(waiting(p), 0);

    await leave();
    server
      ..place = null
      ..version = 'v2'
      ..parts = [file(500, 9000), ...server.parts];
    await p.downloads.sendPlaces();
    expect((server.place!['part'], server.place!['atMs']), (1, 20000));
    expect(waiting(p), 0);
  });

  phone('A refused recording can still be removed, and its place waits', (
    t,
    server,
    p,
  ) async {
    await whole(t, p);
    await p.keeper.kept.stay(_id, (part: 1, at: 5000), 1);
    server.refusal = 'book_not_found';
    final kept = (await p.downloads.items()).single;
    expect(await p.downloads.remove(kept), 0);
    expect((p.sounds as MemorySounds).kept, isEmpty);
    expect(waiting(p), 1);
  });

  phone('A recording stays when the answer is unclear or for someone else', (
    t,
    server,
    p,
  ) async {
    await whole(t, p);
    final before = (p.sounds as MemorySounds).kept.length;
    Future<void> stays() async {
      await p.downloads.reached();
      expect(await p.keeper.kept.list(), hasLength(1));
      expect((p.sounds as MemorySounds).kept, hasLength(before));
    }

    await stays();
    server.refusal = 'library_busy';
    await stays();
    server
      ..refusal = 'book_not_found'
      ..reader = 'bob';
    await stays();
    server.away = true;
    await stays();
  });

  test(
    'Files on the device grow, are cut back and are left out of backups',
    () async {
      final folder = await Directory.systemTemp.createTemp('sounds');
      addTearDown(() => folder.delete(recursive: true));
      final left = <String>[];
      final files = DeviceSounds(
        support: Future.value(folder),
        leaveOutOfBackup: (path) async => left.add(path),
      );
      Uint8List bytes(List<int> of) => Uint8List.fromList(of);
      expect(await files.length('one', '0'), 0);
      await files.add('one', '0', 0, bytes([1, 2, 3, 4]));
      await files.add('one', '0', 4, bytes([5, 6]));
      expect(await files.read('one', '0', 3, 9), [4, 5, 6]);
      await files.add('one', '0', 2, bytes([9]));
      expect(await files.read('one', '0', 0, 9), [1, 2, 9]);
      await files.put('one', 'details', bytes([7]));
      await files.remove('one', '0');
      expect(await files.length('one', '0'), 0);
      expect(await files.length('one', 'details'), 1);
      await files.remove('one');
      expect(await files.length('one', 'details'), 0);
      expect(left, ['${folder.path}/recordings']);
      expect(() => files.length('../one', '0'), throwsArgumentError);
    },
  );
}
