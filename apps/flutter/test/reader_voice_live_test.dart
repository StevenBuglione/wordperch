import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/domain/stage_event.dart';
import 'package:wordperch_playground/domain/voice_playback.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/voice/audio.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/live.dart';
import 'package:wordperch_playground/reader/voice/status.dart';
import 'package:wordperch_playground/reader/voice/tones.dart';

import 'support/voice.dart';

const at = (bookId: 'book', href: 'chapter', offset: 4);
const second = 48000;
const w = ReaderStrings('en');

VoiceAgentInfo agent({bool interrupts = true, bool typed = true}) =>
    VoiceAgentInfo(
      id: 'server',
      name_: 'Home voice',
      destination: 'voice.home',
      paidBy: PluginPayer.owner,
      languages: const [],
      voices: const [SpeechVoice(id: 'bass', name_: 'Bass')],
      voice: 'bass',
      typed: typed,
      interrupts: interrupts,
      actions: const [],
    );

void main() {
  late List<Socket> sockets;
  late Device audio;
  late Conversation talk;
  late int now;
  Socket wire() => sockets.last;
  LiveVoice state() => talk.state.value;

  Conversation holding(VoiceAgentInfo agent) => Conversation(
    () async {
      sockets.add(Socket());
      return wire();
    },
    audio,
    agent,
    now: () => now,
  );

  setUp(() {
    now = 0;
    sockets = [];
    audio = Device();
    talk = holding(agent());
  });
  tearDown(() => talk.dispose());

  Future<void> connected(WidgetTester t) async {
    await talk.start(at);
    expect(state().phase, LivePhase.connecting);
    wire().say({'type': 'connected', 'numbered': true, 'live': true});
    await t.pump();
  }

  Future<void> began(WidgetTester t) async {
    await connected(t);
    await talk.speak();
    audio.rung!();
  }

  Future<void> speech(WidgetTester t, int turn, int answer) async {
    wire().say({'type': 'speech', 'turn': turn, 'answer': answer});
    await t.pump();
  }

  Future<void> heard(
    WidgetTester t,
    int turn,
    String text, {
    bool done = true,
  }) async {
    wire().say({'type': 'heard', 'turn': turn, 'text': text, 'final': done});
    await t.pump();
  }

  Future<void> answer(
    WidgetTester t,
    int number,
    String text, {
    int sound = 0,
    bool done = true,
  }) async {
    wire().say({'type': 'speaking', 'answer': number});
    if (sound > 0) wire().incoming.add(Uint8List(sound));
    wire().say({
      'type': 'answer',
      'answer': number,
      'text': text,
      'final': done,
    });
    await t.pump();
  }

  Future<void> settled(WidgetTester t) =>
      t.pump(const Duration(milliseconds: 600));

  Future<void> working(WidgetTester t, {bool on = true, int? chapter}) async {
    wire().say({'type': 'working', 'on': on, 'chapter': ?chapter});
    await t.pump();
  }

  Future<void> asked(WidgetTester t, int turn, String question) async {
    await speech(t, turn, turn - 1);
    await heard(t, turn, question);
  }

  List<String> said() => [
    for (final (:reader, :text, :stopped) in talk.lines)
      [reader ? 'you:' : 'voice:', text, if (stopped) '(stopped)'].join(' '),
  ];

  Iterable<Object> captured() => wire().sent.whereType<Uint8List>();

  void live(String what, Future<void> Function(WidgetTester) check) =>
      testWidgets(what, (t) async {
        await check(t);
        talk.end();
      });

  live('one start carries several turns and no pause ends it', (t) async {
    await began(t);
    for (var turn = 1; turn <= 3; turn++) {
      await t.pump(const Duration(minutes: 1));
      expect(state().phase, LivePhase.listening);
      await asked(t, turn, 'Question $turn?');
      expect(state().phase, LivePhase.thinking);
      await answer(t, turn, 'Answer $turn.', sound: second);
      expect(state().phase, LivePhase.speaking);
      now += 1000;
      audio.drains.last();
      await settled(t);
      audio.capture!(Uint8List(4));
    }
    expect(state().phase, LivePhase.listening);
    expect((audio.hears, audio.stops), (1, 0));
    expect(captured(), hasLength(3));
    expect(
      wire().sent.where((sent) => sent is Map && sent['type'] == 'listen'),
      hasLength(1),
    );
    expect(said(), [
      for (var turn = 1; turn <= 3; turn++) ...[
        'you: Question $turn?',
        'voice: Answer $turn.',
      ],
    ]);
  });

  live('nothing is captured before the start or after any ending', (t) async {
    await connected(t);
    await t.pump(const Duration(minutes: 1));
    expect(audio.hears, 0);
    expect(state().muted, isTrue);

    for (final (name, why, stop) in <(String, String?, void Function())>[
      ('mute', 'reader', talk.mute),
      ('background', 'away', () => talk.interrupt(background: true)),
      ('microphone lost', 'ended', () => audio.lost!(null)),
      ('another sound', 'sound', talk.quiet),
      ('end', null, talk.end),
    ]) {
      if (talk.phase == TalkPhase.paused) talk.resume();
      expect(audio.hears, audio.stops, reason: 'before $name');
      await talk.speak();
      audio.capture!(Uint8List(4));
      final before = captured().length;
      expect(state().muted, isFalse, reason: name);
      stop();
      if (why != null) {
        expect(wire().sent, contains(equals({'type': 'mute', 'why': why})));
      }
      expect(talk.wentAway, name == 'background');
      audio.capture!(Uint8List(4));
      expect(captured().length, before, reason: name);
      expect(audio.stops, audio.hears, reason: name);
      expect(state().muted, isTrue, reason: name);
      expect(state().input, 0, reason: name);
    }
    expect(audio.releases, 1);
    expect(state().phase, LivePhase.ended);
  });

  live('leaving and changing reader close the microphone', (t) async {
    final left = holding(agent());
    await left.start(at);
    wire().say({'type': 'connected', 'numbered': true, 'live': true});
    await t.pump();
    await left.speak();
    left.dispose();
    audio.capture!(Uint8List(4));
    expect(captured(), isEmpty);
    expect((audio.stops, audio.releases), (1, 1));
    expect(wire().incoming.isClosed, isTrue);
  });

  live('talking over an answer silences it and keeps what was heard', (
    t,
  ) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Mara left the key.', sound: 2 * second);
    now += 1000;
    final silences = audio.silences;
    await speech(t, 2, 1);
    expect(audio.silences, silences + 1);
    expect(talk.playing, isFalse);
    expect(state().phase, LivePhase.interrupted);
    expect(state().answer, (text: 'Mara left', finished: true, stopped: true));
    wire().incoming.add(Uint8List(480));
    await answer(t, 1, 'late', sound: 480);
    expect(audio.samples, hasLength(1));
    await heard(t, 2, 'Wait', done: false);
    expect(state().phase, LivePhase.listening);
    expect(state().reader, (text: 'Wait', finished: false, stopped: false));
    await heard(t, 2, 'Wait, who?');
    await answer(t, 2, 'Jory.', sound: 480);
    expect(audio.samples, hasLength(2));
    expect(said(), [
      'you: Why?',
      'voice: Mara left (stopped)',
      'you: Wait, who?',
      'voice: Jory.',
    ]);
    expect(audio.stops, 0);
  });

  live('an answer nobody heard leaves no line', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Mara left the key.', sound: 2 * second);
    await speech(t, 2, 1);
    expect(said(), ['you: Why?']);
  });

  live('a false start goes back to listening', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Mara left the key.', sound: 2 * second);
    now += 1000;
    await speech(t, 2, 1);
    await heard(t, 2, '');
    expect(state().phase, LivePhase.listening);
    await answer(t, 2, 'As I said.', sound: 480);
    expect(state().phase, LivePhase.speaking);
    expect(said().last, 'voice: As I said.');
  });

  live('interrupting again and again only ever plays the newest', (t) async {
    await began(t);
    for (var turn = 1; turn <= 5; turn++) {
      await asked(t, turn, 'Question $turn?');
      await answer(t, turn, 'One two', sound: second, done: false);
      await answer(t, turn - 1, 'old', sound: second);
      expect(audio.samples, hasLength(turn));
      now += 500;
    }
    expect(audio.silences, 5);
    expect(said().where((line) => line == 'voice: One (stopped)').length, 4);
  });

  live('words written down late stay with their own turn', (t) async {
    await began(t);
    await speech(t, 1, 0);
    await answer(t, 1, 'First answer.', sound: second);
    now += 1000;
    audio.drains.last();
    await speech(t, 2, 1);
    await heard(t, 2, 'Seco', done: false);
    await heard(t, 1, 'First?');
    expect(state().phase, LivePhase.listening);
    expect(state().reader?.text, 'Seco');
    await heard(t, 2, 'Second?');
    expect(said(), ['you: First?', 'voice: First answer.', 'you: Second?']);
  });

  live('mute keeps the answer going and unmute listens again', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Because.', sound: second);
    final silences = audio.silences;
    talk.mute();
    expect(wire().sent.last, {'type': 'mute', 'why': 'reader'});
    expect((state().phase, state().muted), (LivePhase.speaking, true));
    expect(audio.silences, silences);
    now += 1000;
    audio.drains.last();
    await settled(t);
    expect(state().phase, LivePhase.muted);
    await talk.speak();
    expect(wire().sent.last, {'type': 'listen'});
    expect(state().phase, LivePhase.listening);
  });

  live('stop silences the answer and leaves the microphone open', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Mara left the key.', sound: 2 * second);
    now += 1000;
    talk.interrupt();
    expect(wire().sent.last, {'type': 'cancel'});
    expect((state().phase, audio.stops), (LivePhase.listening, 0));
    expect(said().last, 'voice: Mara left (stopped)');
    wire().say({'type': 'stopped', 'answer': 1});
    await asked(t, 2, 'Who?');
    await answer(t, 2, 'Jory.', sound: 480);
    expect(said().last, 'voice: Jory.');
  });

  live('an agent that cannot be interrupted never hears itself', (t) async {
    talk.dispose();
    talk = holding(agent(interrupts: false));
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Because.', sound: second);
    audio.capture!(Uint8List(4));
    expect(captured(), isEmpty);
    now += 1000;
    audio.drains.last();
    audio.capture!(Uint8List(4));
    expect(captured(), hasLength(1));
    expect(audio.stops, 0);
  });

  live('an agent that never ends its answer is listened to again', (t) async {
    talk.dispose();
    talk = holding(agent(interrupts: false));
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Because', done: false);
    audio.capture!(Uint8List(4));
    expect(captured(), isEmpty);
    await t.pump(const Duration(seconds: 20));
    expect(wire().sent.last, {'type': 'listen'});
    audio.capture!(Uint8List(4));
    expect(captured(), hasLength(1));
  });

  live('text only answers play nothing and are kept as shown', (t) async {
    await began(t);
    talk.choose(false);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Mara left', sound: second, done: false);
    expect(audio.samples, isEmpty);
    await speech(t, 2, 1);
    expect(said().last, 'voice: Mara left (stopped)');
    await heard(t, 2, 'Who?');
    await answer(t, 2, 'Jory.');
    await settled(t);
    expect(state().phase, LivePhase.listening);
  });

  live('typing over an answer stops it first', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Because.', sound: second);
    expect(talk.canType, isTrue);
    talk.type('Who?');
    expect(wire().sent.sublist(wire().sent.length - 2), [
      {'type': 'cancel'},
      {'type': 'text', 'text': 'Who?'},
    ]);
    expect((talk.playing, audio.stops), (false, 0));
    expect(state().phase, LivePhase.thinking);
  });

  live('a refused microphone still allows typing', (t) async {
    await connected(t);
    audio.permission = Completer<Microphone>()
      ..complete(const MicrophoneRefused());
    await talk.speak();
    expect(state().problem, LiveProblem.microphone);
    expect((talk.canSpeak, talk.canType), (false, true));
    talk.type('Who?');
    await answer(t, 1, 'Jory.');
    expect(said(), ['you: Who?', 'voice: Jory.']);
    expect(captured(), isEmpty);

    await t.pump(const Duration(seconds: 1));
    audio.permission = null;
    talk.openMicrophone();
    await t.pump();
    expect((state().problem, state().muted), (null, false));
  });

  live('a microphone that fails to start can be tried again', (t) async {
    await connected(t);
    audio.permission = Completer<Microphone>()
      ..complete(const MicrophoneFailed('start:-10875'));
    await talk.speak();
    expect(state().problem, LiveProblem.unopened);
    expect((state().muted, talk.canSpeak), (true, true));
    expect(wire().sent.last, {'type': 'mute', 'fault': 'start:-10875'});
    expect(audio.chimes, isEmpty);

    audio.permission = null;
    talk.openMicrophone();
    await t.pump();
    expect((state().problem, state().muted), (null, false));
    audio.rung!();
    audio.capture!(Uint8List(4));
    expect(captured(), hasLength(1));
  });

  live('a microphone that stops by itself says so, a phone call only mutes', (
    t,
  ) async {
    await began(t);
    audio.lost!('interrupted');
    expect((state().problem, state().muted), (null, true));
    expect(wire().sent.last, {'type': 'mute', 'why': 'interrupted'});
    await talk.speak();
    audio.lost!('silent');
    expect((state().problem, state().muted), (LiveProblem.unopened, true));
    expect(wire().sent.last, {'type': 'mute', 'fault': 'silent'});
    expect(talk.canSpeak, isTrue);
  });

  live('one sound says the voice is ready and one says it hung up', (t) async {
    await connected(t);
    audio.permission = Completer<Microphone>();
    final asking = talk.speak();
    expect(audio.chimes, isEmpty, reason: 'still asking for the microphone');
    audio.permission!.complete(const MicrophoneOpen());
    await asking;
    expect(audio.chimes, [readyTone]);
    audio.capture!(Uint8List(4));
    expect(captured(), isEmpty, reason: 'the voice must not hear the sound');
    audio.rung!();
    audio.capture!(Uint8List(4));
    expect(captured(), hasLength(1));

    talk.mute();
    audio.permission = null;
    await talk.speak();
    expect(audio.chimes, hasLength(1), reason: 'unmuting is silent');

    final stopped = audio.stops;
    await talk.hangUp();
    expect((audio.goodbye, audio.releases), (hangUpTone, 1));
    expect(audio.stops, stopped, reason: 'the phone stays on for the sound');
    talk.end();
    expect(audio.releases, 1);
  });

  live('a dropped call sounds like a hang up', (t) async {
    await began(t);
    wire().emit('dropped');
    await t.pump();
    expect(audio.chimes, [readyTone, hangUpTone]);
    final stopped = audio.stops;
    audio.rung!();
    expect(audio.stops, stopped + 1);
  });

  live('words nobody took as a turn are asked for again', (t) async {
    await began(t);
    wire().emit('missed');
    await t.pump();
    expect((state().phase, state().missed), (LivePhase.listening, true));
    expect(talk.status(w), 'I didn’t catch that. Say it again.');
    await speech(t, 1, 0);
    expect(state().missed, isFalse);
    talk.mute();
    wire().emit('missed');
    await t.pump();
    expect(state().missed, isFalse, reason: 'nobody is listening');
  });

  live('a call that WordPerch ended says why', (t) async {
    await began(t);
    expect(talk.stopped(w), isNull);
    wire().say({
      'type': 'dropped',
      'code': 'voice_not_allowed',
      'reason': 'Stopped',
    });
    await t.pump();
    expect(talk.status(w), contains('WordPerch stopped the call'));
    await talk.start(at);
    expect(talk.stopped(w), isNull);
  });

  for (final (code, words) in [
    ('voice_agent_not_found', 'This voice was turned off on your server.'),
    ('signed_out', 'needs you to sign in again'),
    ('permission_denied', 'AI is turned off for you on this server.'),
    ('sign_in_required', 'Sign in again'),
  ]) {
    live('a call ended by $code says that and not a lost line', (t) async {
      await began(t);
      wire().say({'type': 'dropped', 'code': code, 'reason': 'Stopped'});
      await t.pump();
      expect(talk.status(w), contains(words));
    });
  }

  test('the call sounds are short, soft and end in silence', () {
    for (final tone in [readyTone, hangUpTone]) {
      final samples = tone.buffer.asInt16List();
      final peak = samples.map((s) => s.abs()).reduce((a, b) => a > b ? a : b);
      expect(toneLength(tone), inInclusiveRange(300, 600));
      expect(peak, inInclusiveRange(7000, 7400));
      expect(samples.first.abs() + samples.last.abs(), lessThan(60));
    }
  });

  live('a dropped connection closes the microphone until asked', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    wire().emit('dropped');
    await t.pump();
    expect(
      (state().phase, state().problem),
      (LivePhase.ended, LiveProblem.dropped),
    );
    expect((audio.stops, sockets.length), (0, 1));
    audio.capture!(Uint8List(4));
    expect(captured(), isEmpty, reason: 'nothing is sent after the drop');
    audio.rung!();
    expect(audio.stops, 1);
    talk.resume();
    expect(state().phase, LivePhase.reconnecting);
    await t.pump();
    wire().say({'type': 'connected', 'numbered': true, 'live': true});
    await t.pump();
    expect((state().phase, audio.hears), (LivePhase.muted, 1));
    expect(said(), ['you: Why?']);
  });

  live('an answer that never comes leaves the conversation open', (t) async {
    await began(t);
    await asked(t, 1, 'Mm-hm.');
    await t.pump(const Duration(seconds: 20));
    expect(state().phase, LivePhase.listening);
    expect(state().problem, isNull);
    await answer(t, 1, 'Late but welcome.');
    expect(said().last, 'voice: Late but welcome.');
  });

  live('the state names the agent and voice and moves with the sound', (
    t,
  ) async {
    await began(t);
    var changes = 0;
    talk.state.addListener(() => changes++);
    final loud = Uint8List(second)..fillRange(0, second, 0x40);
    audio.capture!(loud);
    await t.pump(const Duration(milliseconds: meterStep));
    expect(state().input, greaterThan(.8));
    expect((state().agent, state().voice), ('Home voice', 'Bass'));
    await asked(t, 1, 'Why?');
    wire().say({'type': 'speaking', 'answer': 1});
    wire().incoming.add(loud);
    await t.pump(const Duration(milliseconds: 100));
    expect(state().output, greaterThan(.8));
    now += 1000;
    audio.drains.last();
    expect(state().output, 0);
    expect(changes, greaterThan(3));
  });

  live('a short pause between answers never looks like listening', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    final seen = <OrbState>[];
    talk.state.addListener(() {
      final orb = state().orb;
      if (seen.isEmpty || seen.last != orb) seen.add(orb);
    });
    for (var piece = 1; piece <= 3; piece++) {
      await answer(t, piece, 'Part $piece.', sound: second);
      now += 1000;
      audio.drains.last();
      now += 400;
      await t.pump(const Duration(milliseconds: 400));
    }
    expect(seen, [OrbState.speaking]);
    await settled(t);
    expect(seen, [OrbState.speaking, OrbState.listening]);
  });

  live('the reader talking or muting ends the pause at once', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Because.', sound: second);
    now += 1000;
    audio.drains.last();
    expect(state().orb, OrbState.speaking);
    await speech(t, 2, 1);
    expect(state().orb, OrbState.listening);
    await heard(t, 2, 'And?');
    await answer(t, 2, 'So.', sound: second);
    now += 1000;
    audio.drains.last();
    talk.mute();
    expect(state().orb, OrbState.muted);
  });

  live('the agent at work is thinking, then reading a chapter', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Let me look.', sound: second);
    await working(t);
    expect(state().orb, OrbState.speaking);
    now += 1000;
    audio.drains.last();
    await settled(t);
    expect((state().orb, state().chapter), (OrbState.thinking, null));
    await working(t, chapter: 6);
    expect((state().orb, state().chapter), (OrbState.reading, 6));
    talk.mute();
    expect((state().orb, state().muted), (OrbState.reading, true));
    await talk.speak();
    await working(t, on: false);
    expect((state().orb, state().chapter), (OrbState.thinking, null));
    await answer(t, 2, 'She left it.', sound: second);
    expect(state().orb, OrbState.speaking);
  });

  live('stopping ends the work and what it had still to say', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Let me look.', sound: second);
    now += 1000;
    audio.drains.last();
    await working(t, chapter: 6);
    talk.interrupt();
    expect(wire().sent.last, {'type': 'cancel'});
    expect(state().orb, OrbState.listening);
    await working(t, chapter: 7);
    expect(state().orb, OrbState.listening);
    await working(t, on: false);
    wire().say({'type': 'stopped', 'answer': 1});
    await t.pump();
    expect(state().orb, OrbState.listening);
  });

  live('a lost or refused talk has failed and an ended one has not', (t) async {
    await began(t);
    wire().emit('dropped');
    await t.pump();
    expect(
      (state().orb, state().problem),
      (OrbState.failed, LiveProblem.dropped),
    );
    talk.resume();
    expect(state().orb, OrbState.reconnecting);
    await t.pump();
    wire().emit('denied');
    await t.pump();
    expect(
      (state().orb, state().problem),
      (OrbState.failed, LiveProblem.refused),
    );
    final other = holding(agent());
    expect(other.state.value.orb, OrbState.ended);
    other.dispose();
  });

  live('both levels move 25 times a second with what is heard', (t) async {
    await began(t);
    Uint8List rising(int steps) {
      final pcm = ByteData(steps * meterStep * 48);
      for (var i = 0; i < pcm.lengthInBytes; i += 2) {
        final step = i ~/ (meterStep * 48) + 1;
        pcm.setInt16(i, 30 * (1 << step), Endian.little);
      }
      return pcm.buffer.asUint8List();
    }

    Future<List<double>> levels(double Function() read) async {
      final seen = <double>[];
      for (var step = 0; step < 8; step++) {
        seen.add(read());
        now += meterStep;
        await t.pump(const Duration(milliseconds: meterStep));
      }
      return seen;
    }

    audio.capture!(rising(8));
    final spoken = await levels(() => state().input);
    expect(spoken.toSet(), hasLength(8), reason: '25 values a second');
    expect(spoken, [...spoken]..sort());

    await asked(t, 1, 'Why?');
    audio.delay = 200;
    wire().say({'type': 'speaking', 'answer': 1});
    wire().incoming.add(rising(8));
    await t.pump();
    expect(state().output, 0, reason: 'it has arrived but nobody hears it');
    now += 200;
    await t.pump(const Duration(milliseconds: meterStep));
    final played = await levels(() => state().output);
    expect(played.toSet(), hasLength(8));
    expect(played, [...played]..sort());

    audio.capture!(rising(8));
    await t.pump(const Duration(milliseconds: meterStep));
    expect(state().input, greaterThan(0));
    talk.mute();
    expect(state().input, 0);
    audio.capture!(rising(8));
    await t.pump(const Duration(milliseconds: meterStep));
    expect(state().input, 0);
  });

  live('pictures arrive with how much of the answer was heard', (t) async {
    await began(t);
    final events = <StageEvent>[];
    final following = talk.events.listen(events.add);
    await asked(t, 1, 'Why?');
    audio.delay = 100;
    await answer(t, 1, 'Mara left the key.', sound: 2 * second);
    wire().say({
      'type': 'show',
      'answer': 1,
      'at': 10,
      'surface': 'known-1',
      'plain': 'Mara',
      'messages': <Object>[],
    });
    await t.pump();
    expect((events.single.answer, events.single.at), (1, 10));
    expect(events.single.searching, isFalse);
    now += 1100;
    expect(talk.heard, (answer: 1, at: 9, sound: 1000, finished: false));
    now += 1000;
    audio.drains.last();
    expect(talk.heard, (answer: 1, at: 18, sound: 2000, finished: true));
    talk.interrupt();
    unawaited(following.cancel());
  });

  live('a touch is the next question and a control is only a value', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Because.', sound: second);
    talk.touched((
      surface: 'agent-bells',
      thing: 'control',
      value: 5,
      words: '',
    ));
    expect(wire().sent.last, {
      'type': 'touch',
      'surface': 'agent-bells',
      'thing': 'control',
      'value': 5,
    });
    expect(state().orb, OrbState.speaking);
    expect(said(), ['you: Why?', 'voice: Because.']);
    now += 1000;
    talk.touched((
      surface: 'agent-web',
      thing: 'Mara',
      value: null,
      words: 'Who is Mara?',
    ));
    expect(wire().sent.sublist(wire().sent.length - 2), [
      {'type': 'cancel'},
      {
        'type': 'touch',
        'surface': 'agent-web',
        'thing': 'Mara',
        'words': 'Who is Mara?',
      },
    ]);
    expect(said().last, 'you: Who is Mara?');
    expect(state().orb, OrbState.thinking);
  });

  live('a voice that takes no words is never offered a tap', (t) async {
    expect(talk.canTouch, isTrue);
    talk.dispose();
    talk = holding(agent(typed: false));
    expect(talk.canTouch, isFalse);
    await began(t);
    await asked(t, 1, 'Why?');
    final sent = wire().sent.length;
    talk.touched((
      surface: 'agent-web',
      thing: 'Mara',
      value: null,
      words: 'Who is Mara?',
    ));
    expect(wire().sent.length, sent);
    expect(said(), ['you: Why?']);
    talk.touched((
      surface: 'agent-bells',
      thing: 'control',
      value: 5,
      words: '',
    ));
    expect(wire().sent.last, containsPair('value', 5));
  });

  live('words that come late take the place of an unheard answer', (t) async {
    await talk.start(at);
    wire().say({
      'type': 'connected',
      'numbered': true,
      'live': true,
      'saves': true,
    });
    await t.pump();
    await talk.speak();
    await speech(t, 1, 0);
    await answer(t, 1, '', sound: second);
    now += 2000;
    audio.drains.last();
    await t.pump();
    final reports = wire().sent.where(
      (one) => one is Map && one['type'] == 'played',
    );
    expect(reports, isEmpty);
    await heard(t, 1, 'Where is the key?');
    await answer(t, 1, 'By the river.');
    expect(said(), ['you: Where is the key?', 'voice: By the river.']);
    expect(reports.single, containsPair('at', 13));
  });

  live('a conversation about no book names none', (t) async {
    await talk.start(null);
    final open = wire().sent.single as Map;
    expect(open.containsKey('bookId') || open.containsKey('href'), isFalse);
    expect((open['live'], open['shows']), (true, true));
  });

  List<Object> played() => [
    for (final sent in wire().sent)
      if (sent case {'type': 'played'}) sent,
  ];

  live('the server learns how much of each answer was heard', (t) async {
    await began(t);
    wire().say({
      'type': 'connected',
      'numbered': true,
      'live': true,
      'saves': true,
    });
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Because.', sound: second);
    expect(played(), isEmpty);
    now += 1000;
    audio.drains.last();
    expect(played(), [
      {'type': 'played', 'answer': 1, 'at': 8},
    ], reason: 'an answer that played out was heard to its last word');
    await asked(t, 2, 'And?');
    await answer(t, 2, 'Mara left the key.', sound: 2 * second);
    now += 1000;
    await speech(t, 3, 2);
    expect(played().last, {'type': 'played', 'answer': 2, 'at': 9});
    await heard(t, 3, 'So?');
    await answer(t, 3, 'Nobody heard this.');
    expect(played(), hasLength(2), reason: 'its sound may still come');
    talk.end();
    expect(wire().sent.last, {'type': 'end'});
  });

  live('ending mid-answer says what was heard before it says goodbye', (
    t,
  ) async {
    await began(t);
    wire().say({
      'type': 'connected',
      'numbered': true,
      'live': true,
      'saves': true,
    });
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Mara left the key.', sound: 2 * second);
    now += 1000;
    final sent = wire().sent;
    talk.end();
    expect(sent.sublist(sent.length - 2), [
      {'type': 'played', 'answer': 1, 'at': 9},
      {'type': 'end'},
    ]);
  });

  live('a talk names its chat and goes on in it after a lost line', (t) async {
    await talk.start((bookId: 'b', href: 'c', offset: 1), thread: 'chat-1');
    expect((wire().sent.single as Map)['thread'], 'chat-1');
    talk.end();
    await began(t);
    expect((wire().sent.first as Map).containsKey('thread'), isFalse);
    wire().say({'type': 'saved', 'thread': 'chat-2'});
    await t.pump();
    expect(state().thread, 'chat-2');
    wire().emit('dropped');
    await t.pump();
    talk.resume();
    await t.pump();
    expect((wire().sent.first as Map)['thread'], 'chat-2');
  });

  live('the cited passage is the newest one the reader has reached', (t) async {
    await began(t);
    await asked(t, 1, 'Why?');
    await answer(t, 1, 'Mara left the key.', sound: 2 * second);
    void cites(int at, String source, String quote) => wire().say({
      'type': 'show',
      'answer': 1,
      'at': at,
      'surface': quote,
      'plain': quote,
      'source': source,
      'chapter': 3,
      'quote': quote,
      'place': {'href': 'c3', 'start': 4, 'end': 9},
      'messages': <Object>[],
    });
    cites(0, 'quoted', 'first');
    cites(0, 'known', 'only drawn');
    cites(12, 'quoted', 'second');
    await t.pump();
    now += 1000;
    await t.pump(const Duration(milliseconds: meterStep));
    expect(state().cited?.quote, 'first');
    expect(state().cited?.place, (href: 'c3', start: 4, end: 9));
    now += 900;
    await t.pump(const Duration(milliseconds: meterStep));
    expect(state().cited?.quote, 'second');
  });

  group('the work behind an answer', () {
    Json opened() =>
        wire().sent.whereType<Json>().firstWhere((m) => m['type'] == 'open');
    void works() {
      wire().say({'type': 'thinking', 'text': 'Mara asks.', 'source': 'raw'});
      wire().say({
        'type': 'step',
        'call': {
          'type': 'tool_call',
          'callId': 'c1',
          'tool': 'get_chapter',
          'label': 'Reading chapter 1',
          'state': 'running',
        },
      });
    }

    Future<void> starts(WidgetTester t, {bool? thinks}) async {
      await talk.start(at);
      wire().say({
        'type': 'connected',
        'numbered': true,
        'live': true,
        'thinks': ?thinks,
      });
      await t.pump();
      await asked(t, 1, 'Who is Mara?');
      await working(t);
      works();
      await t.pump();
    }

    testWidgets('is not asked for by a screen that cannot show it', (t) async {
      await starts(t, thinks: true);
      expect(opened().containsKey('thinks'), isFalse);
      expect(state().thinking, isNull);
      talk.end();
    });

    testWidgets('is shown once both sides agree', (t) async {
      talk.watchesWork = true;
      await starts(t, thinks: true);
      expect(opened()['thinks'], isTrue);
      expect(state().thinking!.parts, hasLength(2));
      talk.end();
    });

    testWidgets('is left out with an older server', (t) async {
      talk.watchesWork = true;
      await starts(t);
      expect(state().thinking, isNull);
      expect(state().phase, LivePhase.thinking);
      talk.end();
    });
  });
}
