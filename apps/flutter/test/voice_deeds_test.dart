import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/data/voice_receipts.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/voice/deeds.dart';
import 'package:wordperch_playground/reader/voice/reader_hands.dart';
import 'package:wordperch_playground/reader/voice/status.dart';

class Hands implements ReaderHands {
  @override
  ReaderPlace place = (href: 'c2', offset: 14);
  @override
  int chapter = 1;
  @override
  int? chapterAt(ReaderPlace place) => 1;
  @override
  bool playing = false;
  bool stuck = false;
  int refreshed = 0;
  Completer<void>? loading;

  @override
  Future<bool> go(ReaderPlace to) async {
    await loading?.future;
    if (stuck) return false;
    place = to;
    return true;
  }

  @override
  Future<bool> play() async => playing = true;
  @override
  void pause() => playing = false;
  @override
  Future<void> refreshMarks() async {
    refreshed++;
  }
}

const w = ReaderStrings('en');

void main() {
  late Hands hands;
  late VoiceDeeds deeds;
  late List<Map<String, dynamic>> sent;
  late List<String> asked;
  late http.Response Function() reply;

  Map<String, Object> receipt({bool undone = false}) => {
    'id': 'n1',
    'action': 'note',
    'target': 'n1',
    'undone': undone,
    'undoable': !undone,
  };

  setUp(() {
    hands = Hands();
    sent = [];
    asked = [];
    reply = () => http.Response(jsonEncode(receipt()), 200);
    final api = Api(
      Uri.parse('https://books.test'),
      client: MockClient((request) async {
        asked.add('${request.method} ${request.url.path}');
        return reply();
      }),
    );
    deeds = VoiceDeeds(hands, VoiceReceipts(api))
      ..attach((message) => sent.add(message.toJson()), hands.place);
  });
  tearDown(() => deeds.detach());

  VoiceAction move(String id, {String href = 'c1', bool? play}) => VoiceAction(
    action: 'chapter',
    id: id,
    place: VoicePlace(href: href, offset: 0),
    play: play,
  );

  VoiceOutcome outcome(
    String id,
    String action,
    String state, {
    String? reason,
    bool? undo,
    bool? playing,
  }) => VoiceOutcome(
    id: id,
    action: action,
    state: state,
    reason: reason,
    undo: undo,
    playing: playing,
  );

  void askNote() => deeds.asked(
    const VoiceQuestion(
      id: 'n1',
      action: 'note',
      place: VoicePlace(href: 'c2', offset: 12),
      words: 'Mara lied',
      quote: 'Gamma three.',
    ),
  );

  test('a question says what a yes would do', () {
    void asks(String action, {bool? ahead}) => deeds.asked(
      VoiceQuestion(
        id: 'q-$action',
        action: action,
        place: const VoicePlace(href: 'c1', offset: 0),
        ahead: ahead,
      ),
    );
    asks('chapter');
    expect(deeds.latest?.said(w), 'Go to chapter 1?');
    asks('chapter', ahead: true);
    expect(deeds.latest?.said(w), startsWith('That’s past where you’ve read.'));
    asks('bookmark');
    expect(deeds.latest?.said(w), 'Bookmark this place?');
    expect(deeds.latest?.yes(w), 'Yes');
    deeds.answer(yes: true);
    expect(sent.single, {'type': 'confirm', 'id': 'q-bookmark', 'yes': true});
    expect(deeds.latest?.state, DeedState.saving);
  });

  test(
    'a move reports where the reader really is and keeps the way back',
    () async {
      await deeds.perform(move('m1'), wanted: true);
      expect(sent.single, {
        'type': 'performed',
        'id': 'm1',
        'done': true,
        'href': 'c1',
        'offset': 0,
        'playing': false,
      });
      expect(deeds.wayBack, isNull, reason: 'the server has not confirmed it');
      deeds.became(
        const VoiceOutcome(
          id: 'm1',
          action: 'chapter',
          state: 'done',
          undo: true,
          place: VoicePlace(href: 'c1', offset: 0),
        ),
      );
      expect(deeds.latest?.said(w), 'You’re in chapter 1.');
      expect(deeds.wayBack, (href: 'c2', offset: 14));
      await deeds.goBack();
      expect(hands.place, (href: 'c2', offset: 14));
      expect(deeds.wayBack, isNull);
      expect(sent.last, {'type': 'place', 'href': 'c2', 'offset': 14});
      expect(deeds.latest?.said(w), w.voiceReturned);
    },
  );

  test(
    'a move that fails or was interrupted leaves everything as it was',
    () async {
      hands.stuck = true;
      await deeds.perform(move('m1'), wanted: true);
      hands.stuck = false;
      await deeds.perform(move('m2'), wanted: false);
      expect([for (final frame in sent) frame['done']], [false, false]);
      expect(hands.place, (href: 'c2', offset: 14));
      deeds.became(
        outcome('m2', 'chapter', 'failed', reason: 'voice_reader_did_not'),
      );
      expect(deeds.wayBack, isNull);
      expect(deeds.latest?.said(w), w.voiceActFailed);
    },
  );

  test('moves happen one at a time, each with its own way back', () async {
    hands.loading = Completer();
    final first = deeds.perform(move('m1'), wanted: true);
    final second = deeds.perform(move('m2', href: 'c3'), wanted: true);
    hands.loading!.complete();
    await Future.wait([first, second]);
    expect([for (final frame in sent) frame['id']], ['m1', 'm2']);
    deeds
      ..became(outcome('m1', 'chapter', 'done', undo: true))
      ..became(outcome('m2', 'chapter', 'done', undo: true));
    expect(deeds.wayBack, (href: 'c1', offset: 0));
  });

  test(
    'navigation never starts playback, and playback ends the talk',
    () async {
      var ended = 0;
      deeds.onPlaying = () => ended++;
      await deeds.perform(move('m1'), wanted: true);
      deeds.became(
        outcome('m1', 'chapter', 'done', undo: true, playing: false),
      );
      expect((hands.playing, ended), (false, 0));
      await deeds.perform(move('m2', play: true), wanted: true);
      deeds.became(outcome('m2', 'chapter', 'done', undo: true, playing: true));
      expect((hands.playing, ended, deeds.readsOn), (true, 1, true));
    },
  );

  test('everything goes quiet before the book is read aloud', () async {
    final order = <String>[];
    deeds
      ..detach()
      ..attach(
        (message) => order.add(message.toJson()['type'] as String),
        hands.place,
        quiet: () => order.add('quiet, reading: ${hands.playing}'),
      );
    await deeds.perform(move('m1'), wanted: true);
    expect(order, ['performed']);
    await deeds.perform(
      const VoiceAction(action: 'continue', id: 'm2'),
      wanted: true,
    );
    await deeds.perform(move('m3', play: true), wanted: true);
    expect(order.skip(1), [
      'quiet, reading: false',
      'performed',
      'quiet, reading: true',
      'performed',
    ]);
  });

  test('a note is saved only when the server says so', () async {
    askNote();
    expect(deeds.latest?.words, 'Mara lied');
    deeds.answer(yes: true);
    expect(sent.single, {'type': 'confirm', 'id': 'n1', 'yes': true});
    expect(deeds.latest?.said(w), w.voiceSavingNow);
    deeds
      ..answer(yes: true)
      ..heardMore();
    expect(sent, hasLength(1));
    deeds.became(outcome('n1', 'note', 'saved', undo: true));
    expect(deeds.latest?.said(w), w.voiceNoteSaved);
    deeds.heardMore();
    expect(deeds.latest?.undoable, isTrue, reason: 'Undo outlives an answer');
    reply = () => http.Response(jsonEncode(receipt(undone: true)), 200);
    await deeds.undo();
    expect(asked, ['DELETE /api/v2/me/voice/actions/n1']);
    expect(deeds.latest?.said(w), w.voiceNoteUndone);
    expect(hands.refreshed, 2);
  });

  test('a lost confirmation is looked up, never sent again', () async {
    askNote();
    deeds
      ..answer(yes: true)
      ..detach();
    await deeds.settled;
    expect(asked, ['GET /api/v2/me/voice/actions/n1']);
    expect(deeds.latest?.state, DeedState.saved);
    expect(deeds.latest?.undoable, isTrue);
  });

  test(
    'a lost confirmation that saved nothing, or cannot be checked, says so',
    () async {
      reply = () => http.Response('{"code":"voice_action_not_found"}', 404);
      askNote();
      deeds
        ..answer(yes: true)
        ..detach();
      await deeds.settled;
      expect(deeds.latest?.said(w), w.voiceNoteFailed);

      reply = () => throw http.ClientException('offline');
      deeds.attach((message) => sent.add(message.toJson()), hands.place);
      askNote();
      deeds
        ..answer(yes: true)
        ..detach();
      await deeds.settled;
      expect(deeds.latest?.said(w), w.voiceNotSure);
      reply = () => http.Response(jsonEncode(receipt()), 200);
      await deeds.checkAgain();
      expect(deeds.latest?.state, DeedState.saved);
    },
  );

  test('losing the talk or cancelling drops an unanswered note', () {
    askNote();
    deeds.answer(yes: false);
    expect(sent.single['yes'], isFalse);
    expect(deeds.latest, isNull);
    askNote();
    deeds.detach();
    expect(deeds.latest?.state, DeedState.dismissed);
    expect(asked, isEmpty);
  });

  test(
    'an Undo the server refuses says why and is not offered again',
    () async {
      askNote();
      deeds.became(outcome('n1', 'note', 'saved', undo: true));
      reply = () => http.Response('{"code":"voice_action_changed"}', 409);
      await deeds.undo();
      expect(deeds.latest?.said(w), w.voiceUndoChanged);
      expect(deeds.latest?.undoable, isFalse);
    },
  );

  test('only a chapter asked by number offers the list of names', () {
    var opened = 0;
    final named = VoiceDeeds(Hands(), deeds.receipts, contents: () => opened++);
    addTearDown(named.dispose);
    named.unclear(const VoiceUnclear(reason: 'chapter'));
    expect(named.latest!.said(w), w.voiceUnclearChapter);
    expect(named.chapterList, isNull);
    named.unclear(const VoiceUnclear(reason: 'only_named'));
    expect(named.latest!.said(w), w.voiceChaptersOnlyNamed);
    named.chapterList!();
    expect(opened, 1);
  });
}
