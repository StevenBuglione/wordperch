import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/music/phone_player.dart';
import 'package:wordperch_playground/reader/music/player.dart';
import 'package:wordperch_playground/reader/now_playing.dart';
import 'package:wordperch_playground/reader/voice/audio.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/speech/live_voice.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/speech/speaker.dart';

import 'support/music.dart';
import 'support/voice.dart';

http.Response refused(String code, [int status = 409]) =>
    http.Response('{"code":"$code"}', status);

class Reader implements Speaker {
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary word, {
    bool deviceOnly = false,
  }) => Future<bool>.delayed(const Duration(minutes: 30), () => true);

  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}

class _Goodbye extends Device {
  final said = Completer<void>();
  @override
  Future<void> release([Uint8List? last]) async {
    await super.release(last);
    await said.future;
  }
}

void main() {
  void leaves() {
    for (final state in [
      AppLifecycleState.inactive,
      AppLifecycleState.hidden,
      AppLifecycleState.paused,
    ]) {
      TestWidgetsFlutterBinding.instance.handleAppLifecycleStateChanged(state);
    }
  }

  void returns() {
    for (final state in [
      AppLifecycleState.hidden,
      AppLifecycleState.inactive,
      AppLifecycleState.resumed,
    ]) {
      TestWidgetsFlutterBinding.instance.handleAppLifecycleStateChanged(state);
    }
  }

  group('On this phone', () {
    testWidgets('A book nobody chose music for stays silent', (t) async {
      final rig = await MusicRig.open(t, step: 'choose');
      expect(rig.music.offered, isTrue);
      expect((rig.music.on, rig.music.due), (false, null));
      expect(rig.outputs, isEmpty);
    });

    testWidgets('Chosen music plays, fades in and shows on the lock screen', (
      t,
    ) async {
      final rig = await MusicRig.open(t);
      expect(rig.music.playing, isTrue);
      expect(rig.output.song, 't-0-0');
      expect(rig.heard, isTrue);
      expect(rig.output.level, closeTo(.25, .001));
      final shown = rig.output.shown!;
      expect(
        (shown.title, shown.artist, shown.playing),
        ('Low water', 'Anna Vale', true),
      );
      expect(
        jsonEncode(shown.title + (shown.artist ?? '')),
        isNot(contains('River Gate')),
      );
    });

    testWidgets('It waits for a screen reader or another app’s sound', (
      t,
    ) async {
      final spoken = await MusicRig.open(t, screenReader: true);
      expect(spoken.heard, isFalse);
      spoken.music.play();
      await spoken.settle();
      expect(spoken.heard, isTrue);
      final busy = await MusicRig.open(t, others: true);
      expect(busy.heard, isFalse);
      expect(busy.music.playing, isFalse);
      busy.music.play();
      await busy.settle();
      expect(busy.heard, isTrue);
    });

    testWidgets('It follows the chapters, silence and all', (t) async {
      final rig = await MusicRig.open(t);
      await rig.chapter(1);
      expect(rig.output.sounds.length, 1);
      await rig.chapter(2);
      expect(rig.output.song, 't-6-0');
      await rig.chapter(5);
      expect(rig.heard, isFalse);
      expect(rig.music.due, isNull);
      await rig.chapter(6);
      expect(rig.output.song, 't-3-0');
      expect(rig.heard, isTrue);
    });

    testWidgets('Leafing back and forth never restarts a song', (t) async {
      final rig = await MusicRig.open(t);
      for (final chapter in [1, 2, 1, 2, 1]) {
        await rig.r.load(chapter, 0);
        await rig.settle(const Duration(milliseconds: 300));
      }
      await rig.settle();
      expect(rig.output.sounds.length, 1);
      expect(rig.heard, isTrue);
    });

    testWidgets('It lowers under Listen and comes back', (t) async {
      final rig = await MusicRig.open(t);
      final player = ListenController(rig.r, engine: Reader());
      final full = rig.output.level;
      player.toggle();
      await rig.settle();
      expect(rig.r.speaking.value, isTrue);
      expect(rig.output.level, closeTo(full * .35 * .35, .001));
      expect(rig.heard, isTrue);
      player.pause();
      await rig.settle();
      expect(rig.output.level, closeTo(full, .001));
      player.dispose();
      await t.pump(const Duration(minutes: 31));
    });

    testWidgets('Live voice stops it, and it comes back by itself', (t) async {
      final rig = await MusicRig.open(t);
      final device = _Goodbye();
      late final VoiceAudio audio;
      await t.pumpWidget(
        VoiceScope(
          (_, _, _) => throw StateError('unused'),
          audio: () => device,
          child: Builder(
            builder: (context) {
              audio = voiceAudio(context);
              return const SizedBox();
            },
          ),
        ),
      );
      await rig.settle();
      expect(rig.heard, isFalse);
      expect(rig.music.wanted, isTrue);
      unawaited(audio.release());
      expect(device.releases, 1);
      await rig.settle();
      expect(rig.heard, isFalse);
      device.said.complete();
      await rig.settle();
      expect(rig.heard, isTrue);
      expect(rig.output.sounds.length, 1);
    });

    testWidgets('Live voice never starts music that was paused', (t) async {
      final rig = await MusicRig.open(t);
      rig.music.pause();
      await rig.settle();
      final hangUp = liveVoice.begin();
      await rig.settle();
      hangUp();
      hangUp();
      await rig.settle();
      expect(liveVoice.value, isFalse);
      expect(rig.heard, isFalse);
    });

    testWidgets('A call stops it at once, and the end of the call resumes it', (
      t,
    ) async {
      final rig = await MusicRig.open(t);
      rig.output.signal(MusicSignal.interrupted);
      expect(rig.output.playing, isFalse);
      await rig.settle();
      expect(rig.music.playing, isFalse);
      rig.output.signal(MusicSignal.resumed);
      await rig.settle();
      expect(rig.heard, isTrue);
      expect(rig.output.sounds.length, 1);
    });

    testWidgets('Taking headphones out pauses it until the reader plays', (
      t,
    ) async {
      final rig = await MusicRig.open(t);
      rig.output.signal(MusicSignal.unplugged);
      expect(rig.output.playing, isFalse);
      await rig.settle();
      rig.output.signal(MusicSignal.resumed);
      await rig.settle();
      expect(rig.heard, isFalse);
      rig.output.signal(MusicSignal.play);
      await rig.settle();
      expect(rig.heard, isTrue);
    });

    testWidgets('The lock screen plays, pauses and skips', (t) async {
      final rig = await MusicRig.open(t);
      rig.output.signal(MusicSignal.pause);
      await rig.settle();
      expect((rig.heard, rig.output.shown!.playing), (false, false));
      rig.output.signal(MusicSignal.toggle);
      await rig.settle();
      expect(rig.heard, isTrue);
      rig.output.signal(MusicSignal.next);
      await rig.settle();
      expect(rig.output.song, 't-0-1');
      expect(rig.output.shown!.title, 'Ropes');
    });

    testWidgets('Listen keeps the lock screen for the book', (t) async {
      final rig = await MusicRig.open(t);
      NowPlaying.shown.value = true;
      await rig.settle();
      expect(rig.output.shown, isNull);
      expect(rig.heard, isTrue);
      NowPlaying.shown.value = false;
      await rig.settle();
      expect(rig.output.shown, isNotNull);
    });

    testWidgets('It fades out a minute after the app is left', (t) async {
      final rig = await MusicRig.open(t);
      leaves();
      await rig.settle(const Duration(seconds: 50));
      expect(rig.heard, isTrue);
      await rig.settle(const Duration(seconds: 14));
      expect(rig.heard, isFalse);
      returns();
      await rig.settle();
      expect(rig.heard, isTrue);
      expect(rig.output.sounds.length, 1);
    });

    testWidgets('Play on the lock screen keeps it going', (t) async {
      final rig = await MusicRig.open(t);
      leaves();
      await rig.settle(const Duration(seconds: 5));
      rig.output
        ..signal(MusicSignal.pause)
        ..signal(MusicSignal.play);
      await rig.settle(const Duration(seconds: 90));
      expect(rig.heard, isTrue);
      returns();
      await rig.settle();
    });

    testWidgets('It carries on locked while the book is being read aloud', (
      t,
    ) async {
      final rig = await MusicRig.open(t);
      rig.r.speaking.value = true;
      leaves();
      await rig.settle(const Duration(seconds: 90));
      expect(rig.heard, isTrue);
      rig.r.speaking.value = false;
      await rig.settle();
      expect(rig.heard, isFalse);
      returns();
      await rig.settle();
    });

    testWidgets('A voice that stops as the app is left still leaves a minute', (
      t,
    ) async {
      final rig = await MusicRig.open(t);
      rig.r.speaking.value = true;
      leaves();
      await rig.settle(const Duration(seconds: 1));
      rig.r.speaking.value = false;
      await rig.settle(const Duration(seconds: 40));
      expect(rig.heard, isTrue);
      await rig.settle(const Duration(seconds: 30));
      expect(rig.heard, isFalse);
      returns();
      await rig.settle();
    });

    testWidgets('After the app lock it waits to be unlocked', (t) async {
      final opened = Completer<void>();
      final rig = await MusicRig.open(t, unlocked: () => opened.future);
      leaves();
      await rig.settle(const Duration(seconds: 70));
      returns();
      await rig.settle();
      expect(rig.heard, isFalse);
      opened.complete();
      await rig.settle();
      expect(rig.heard, isTrue);
    });

    testWidgets('A song that can’t play is passed over, and an album says so', (
      t,
    ) async {
      final rig = await MusicRig.open(t);
      rig.output.signal(MusicSignal.failed);
      await rig.settle();
      expect(rig.output.song, 't-0-1');
      rig.output.plays = false;
      rig.music.next();
      await rig.settle();
      expect(rig.music.trouble, MusicTrouble.cannotPlay);
      expect(rig.heard, isFalse);
      expect(rig.music.due!.item, 'a-0');
      rig.output.plays = true;
      rig.music.play();
      await rig.settle();
      expect(rig.heard, isTrue);
    });

    testWidgets('Missing music is silence, and the choice is kept', (t) async {
      final rig = await MusicRig.open(
        t,
        instead: (path, request) =>
            path.endsWith('/items') ? refused('music_not_found', 404) : null,
      );
      expect(rig.music.trouble, MusicTrouble.missing);
      expect((rig.music.on, rig.music.due!.item), (true, 'a-0'));
      expect(rig.heard, isFalse);
    });

    testWidgets('A lost connection waits quietly and then plays', (t) async {
      var lost = true;
      final rig = await MusicRig.open(
        t,
        instead: (path, request) => lost && path.endsWith('/items')
            ? refused('music_unreachable', 503)
            : null,
      );
      expect((rig.music.waiting, rig.music.trouble), (true, null));
      lost = false;
      await rig.settle(const Duration(seconds: 10));
      expect((rig.music.waiting, rig.heard), (false, true));
    });

    testWidgets('Access taken away ends the music', (t) async {
      var gone = false;
      final rig = await MusicRig.open(
        t,
        instead: (path, request) => !gone
            ? null
            : path == 'me/music'
            ? http.Response('{"sources":[]}', 200)
            : path.contains('/items')
            ? refused('music_source_not_found', 404)
            : null,
      );
      gone = true;
      rig.output.refuses = const ApiFailure(404, 'music_source_not_found');
      rig.music.next();
      await rig.settle();
      expect(rig.music.offered, isFalse);
      expect(rig.outputs.every((o) => o.disposed), isTrue);
    });

    testWidgets('Closing the book ends it', (t) async {
      final rig = await MusicRig.open(t);
      rig.leave();
      await t.pump();
      expect(rig.output.disposed, isTrue);
    });

    testWidgets('Paused stays paused when the book is opened again', (t) async {
      final rig = await MusicRig.open(t);
      rig.music.pause();
      expect(rig.session.music.quieted, contains('test'));
      rig.music.play();
      expect(rig.session.music.quieted, isEmpty);
      await rig.settle();
    });

    testWidgets('Reading place, Listen place and speed never move', (t) async {
      final rig = await MusicRig.open(t);
      final r = rig.r;
      await r.load(0, 0);
      r.seek(120);
      await rig.settle();
      final rate = r.look.rate;
      final before = (r.section, r.offset, r.wpm, r.changed);
      final chose = rig.session.music.choices('test');
      rig.music
        ..setVolume(.8)
        ..pause();
      await rig.settle();
      rig.music
        ..play()
        ..next();
      await rig.settle();
      await rig.phone.seek(40);
      final source = rig.music.source!;
      await chose.use(
        source,
        await rig.session.music.shelf.item('wordperch-music-files', 'a-2'),
      );
      await chose.turn(on: false);
      await rig.settle();
      expect((r.section, r.offset, r.wpm, r.changed), before);
      expect(r.look.rate, rate);
    });

    testWidgets('A new choice plays at once; turning it off stops it', (
      t,
    ) async {
      final rig = await MusicRig.open(t, step: 'choose');
      final choices = rig.session.music.choices('test');
      final source = rig.session.music.sources.first;
      final item = await rig.session.music.shelf.item(
        'wordperch-music-files',
        'a-1',
      );
      await choices.use(source, item);
      await rig.settle();
      expect((rig.output.song, rig.heard), ('t-1-0', true));
      await choices.turn(on: false);
      await rig.settle();
      expect((rig.heard, rig.music.on), (false, false));
    });

    testWidgets('Hearing a song in the picker rests the book’s music', (
      t,
    ) async {
      final rig = await MusicRig.open(t);
      final desk = rig.session.music;
      desk.preview.hear(
        desk.sources.first,
        await desk.shelf.item('wordperch-music-files', 't-1-1'),
      );
      await rig.settle();
      expect(rig.outputs.first.playing, isFalse);
      expect((rig.outputs.last.song, rig.heard), ('t-1-1', true));
      desk.preview.stop();
      await rig.settle();
      expect(rig.outputs.first.playing, isTrue);
      expect(rig.outputs.last.disposed, isTrue);
    });
  });

  group('On a speaker', () {
    testWidgets(
      'A player left where the reader chose is picked up, not begun',
      (t) async {
        final rig = await MusicRig.open(t, step: 'speaker');
        expect(rig.outputs, isEmpty);
        expect(rig.replies.commands, isEmpty);
        expect(rig.remote.sounding, isTrue);
        expect(rig.music.playing, isTrue);
        rig.music.pause();
        await rig.settle();
        expect(rig.replies.commands.single, contains('"pause"'));
      },
    );

    testWidgets('Nothing starts there until the reader presses play', (
      t,
    ) async {
      var playing = false;
      http.Response? quiet(String path, http.Request request) {
        if (!path.endsWith('/player')) return null;
        if (request.method == 'POST') {
          playing = (jsonDecode(request.body) as Map)['action'] == 'play';
        }
        return http.Response(jsonEncode({'playing': playing}), 200);
      }

      final rig = await MusicRig.open(t, step: 'speaker', instead: quiet);
      expect(rig.music.playing, isFalse);
      await rig.chapter(2);
      expect(rig.replies.commands, isEmpty);
      expect(rig.replies.asked.where((a) => a.contains('/chapter')), isEmpty);
      rig.music.play();
      await rig.settle();
      expect(rig.replies.commands.single, contains('"play"'));
      expect(rig.replies.commands.single, contains('a-6'));
    });

    testWidgets('Choosing another place starts nothing there', (t) async {
      final rig = await MusicRig.open(t, step: 'speaker');
      final study = rig.music.places!.known!.destinations.last;
      await rig.music.choosePlace(study);
      await rig.settle();
      expect(rig.replies.commands.single, contains('"pause"'));
      expect(
        rig.replies.asked.lastIndexWhere((a) => a.contains('/player')),
        lessThan(rig.replies.asked.indexWhere((a) => a.startsWith('PUT'))),
      );
      expect(rig.music.places!.name, 'Study');
      expect(rig.music.playing, isFalse);
      await rig.music.playHere();
      await rig.settle();
      expect(rig.music.elsewhere, isFalse);
      expect(rig.heard, isFalse);
      rig.music.play();
      await rig.settle();
      expect(rig.music.player, isA<PhonePlayer>());
      expect(rig.heard, isTrue);
      expect(rig.replies.commands, hasLength(1));
    });

    testWidgets('A speaker that goes away stops the music where it was', (
      t,
    ) async {
      final rig = await MusicRig.open(t, step: 'gone');
      expect(rig.music.trouble, MusicTrouble.lostPlace);
      expect(rig.music.places!.name, 'Kitchen');
      expect(rig.outputs, isEmpty);
      expect(rig.music.playing, isFalse);
    });

    testWidgets('It lowers there only when the speaker can', (t) async {
      final rig = await MusicRig.open(t, step: 'speaker');
      rig.r.speaking.value = true;
      await rig.settle();
      expect(
        rig.replies.commands.single,
        allOf(contains('"volume"'), contains('15')),
      );
      rig.r.speaking.value = false;
      await rig.settle();
      expect(rig.replies.commands.last, contains('42'));
    });

    testWidgets('A speaker with no volume pauses under Listen instead', (
      t,
    ) async {
      http.Response? plain(String path, http.Request request) =>
          path == 'me/music'
          ? http.Response(
              jsonEncode({
                'sources': [
                  {
                    'id': 'sample-speakers',
                    'name': 'Speakers',
                    'destination': 'here',
                    'paidBy': 'NOBODY',
                    'can': {
                      'streams': false,
                      'controls': true,
                      'lists': <String>[],
                      'searches': false,
                      'artwork': false,
                      'metadata': false,
                      'destinations': false,
                      'actions': ['play', 'pause'],
                    },
                  },
                ],
              }),
              200,
            )
          : null;
      final rig = await MusicRig.open(t, step: 'speaker', instead: plain);
      expect(
        (rig.remote.skips, rig.remote.seeks, rig.remote.volume),
        (false, false, null),
      );
      expect(rig.music.places, isNull);
      rig.r.speaking.value = true;
      await rig.settle();
      expect(rig.replies.commands.single, contains('"pause"'));
      rig.r.speaking.value = false;
      await rig.settle();
      expect(rig.replies.commands.last, contains('"play"'));
    });

    testWidgets(
      'Leaving the app leaves it playing; closing the book stops it',
      (t) async {
        final rig = await MusicRig.open(t, step: 'speaker');
        leaves();
        await rig.settle(const Duration(seconds: 90));
        expect(rig.replies.commands, isEmpty);
        returns();
        await rig.settle();
        rig.leave();
        await rig.settle();
        expect(rig.replies.commands.single, contains('"pause"'));
      },
    );

    testWidgets('The source is never told about the book', (t) async {
      final rig = await MusicRig.open(t, step: 'speaker');
      await rig.chapter(2);
      rig.music
        ..pause()
        ..play();
      await rig.settle();
      for (final asked in rig.replies.asked.where(
        (line) => line.contains('me/music/'),
      )) {
        for (final secret in ['River Gate', 'Mae Linden', 'last ferry']) {
          expect(asked, isNot(contains(secret)));
        }
      }
    });
  });

  testWidgets('Volume is kept for next time on the phone only', (t) async {
    final rig = await MusicRig.open(t);
    rig.music
      ..setVolume(.8)
      ..keepVolume(.8);
    await rig.settle();
    expect(rig.output.level, closeTo(.64, .001));
    expect(rig.r.look.musicVolume, .8);
  });
}
