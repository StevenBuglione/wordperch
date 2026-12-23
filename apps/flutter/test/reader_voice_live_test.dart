import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/live.dart';

import 'support/voice.dart';

const at = (bookId: 'book', href: 'chapter', offset: 4);
const second = 48000;

VoiceAgentInfo agent({bool interrupts = true}) => VoiceAgentInfo(
  id: 'server',
  name_: 'Home voice',
  destination: 'voice.home',
  paidBy: PluginPayer.owner,
  languages: const [],
  voices: const [SpeechVoice(id: 'bass', name_: 'Bass')],
  voice: 'bass',
  typed: true,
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

    for (final (name, stop) in <(String, void Function())>[
      ('mute', talk.mute),
      ('background', () => talk.interrupt(background: true)),
      ('microphone lost', () => audio.lost!()),
      ('end', talk.end),
    ]) {
      if (talk.phase == TalkPhase.paused) talk.resume();
      expect(audio.hears, audio.stops, reason: 'before $name');
      await talk.speak();
      audio.capture!(Uint8List(4));
      final before = captured().length;
      expect(state().muted, isFalse, reason: name);
      stop();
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
    expect(wire().sent.last, {'type': 'mute'});
    expect((state().phase, state().muted), (LivePhase.speaking, true));
    expect(audio.silences, silences);
    now += 1000;
    audio.drains.last();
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
    audio.permission = Completer<bool>()..complete(false);
    await talk.speak();
    expect(state().problem, LiveProblem.microphone);
    expect((talk.canSpeak, talk.canType), (false, true));
    talk.type('Who?');
    await answer(t, 1, 'Jory.');
    expect(said(), ['you: Who?', 'voice: Jory.']);
    expect(captured(), isEmpty);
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
    expect((audio.stops, sockets.length), (1, 1));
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
}
