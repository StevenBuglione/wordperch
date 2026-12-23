import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/data/voice_receipts.dart';
import 'package:wordperch_playground/data/voice_wire.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/voice/audio.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/deeds.dart';
import 'package:wordperch_playground/reader/voice/status.dart';

import 'voice_deeds_test.dart' show Hands;

const w = ReaderStrings('en');
const at = (bookId: 'book', href: 'chapter', offset: 4);

VoiceAgentInfo homeVoice({
  String id = 'server',
  String name = 'Home voice',
  bool? allowed,
  bool typed = true,
  List<String> actions = const [],
  List<SpeechVoice> voices = const [],
}) => VoiceAgentInfo(
  id: id,
  name_: name,
  destination: 'voice.home:8000',
  kept: 'Nothing',
  paidBy: PluginPayer.owner,
  allowed: allowed,
  languages: const [],
  voices: voices,
  typed: typed,
  interrupts: true,
  actions: actions,
);

http.Response offered(List<VoiceAgentInfo> agents, {String? chosen}) =>
    http.Response(
      jsonEncode(VoiceAgents(agents: agents, chosen: chosen).toJson()),
      200,
    );

class Device implements VoiceAudio {
  final samples = <Uint8List>[];
  final drains = <void Function()>[];
  void Function(Uint8List)? capture;
  int stops = 0, releases = 0, silences = 0;
  Completer<bool>? permission;
  @override
  Future<bool> hear(void Function(Uint8List) chunk) {
    capture = chunk;
    return permission?.future ?? Future.value(true);
  }

  @override
  void stopHearing() {
    stops++;
  }

  @override
  void play(Uint8List pcm, void Function() drained) {
    samples.add(pcm);
    drains.add(drained);
  }

  @override
  void silence() {
    silences++;
  }

  @override
  void release() {
    releases++;
  }
}

class Socket implements VoiceWire {
  final incoming = StreamController<Object>();
  final sent = <Object>[];
  @override
  Stream<Object> get frames => incoming.stream;
  @override
  void close() => unawaited(incoming.close());
  @override
  void send(Object message) {
    sent.add(message is String ? jsonDecode(message) as Object : message);
  }

  void say(Map<String, Object> message) => incoming.add(jsonEncode(message));

  void emit(String type, {String text = '', bool done = false}) {
    incoming.add(
      jsonEncode({
        'type': type,
        ...switch (type) {
          'heard' || 'answer' => {'text': text, 'final': done},
          'denied' => {'code': 'voice_unavailable', 'reason': 'Off'},
          'dropped' => {'code': 'voice_dropped', 'reason': 'Stopped'},
          'ended' => {'reason': 'ended', 'seconds': 1},
          _ => const <String, Object>{},
        },
      }),
    );
  }
}

void main() {
  late List<Socket> sockets;
  late Device audio;
  late Conversation talk;
  Socket wire() => sockets.last;
  setUp(() {
    sockets = [];
    audio = Device();
    talk = Conversation(
      () async {
        sockets.add(Socket());
        return wire();
      },
      audio,
      voiceNamed('Home voice'),
    );
  });
  tearDown(() => talk.dispose());

  Future<void> ready(WidgetTester tester) async {
    await talk.start(at);
    expect(talk.canSpeak, isFalse);
    expect(audio.capture, isNull);
    expect(wire().sent, [
      {
        'type': 'open',
        'bookId': 'book',
        'href': 'chapter',
        'offset': 4,
        'replies': 'spoken',
        'numbered': true,
      },
    ]);
    wire().emit('connected');
    await tester.pump();
  }

  testWidgets('explicit window, one final transcript and last playback wins', (
    t,
  ) async {
    await ready(t);
    await talk.speak();
    final bytes = Uint8List.fromList([1, 2]);
    final chunk = audio.capture!;
    chunk(bytes);
    expect(wire().sent.last, bytes);
    wire().emit('heard', text: 'Hel');
    wire().emit('heard', text: 'lo');
    await t.pump();
    expect(talk.hearing, 'Hello');
    wire().emit('heard', text: 'Hello?', done: true);
    await t.pump();
    chunk(bytes);
    expect(wire().sent.length, 3);
    expect(audio.stops, 1);
    expect(talk.phase, TalkPhase.thinking);
    wire().emit('answer', text: 'One ');
    wire().incoming.add(bytes);
    wire().incoming.add(bytes);
    wire().emit('answer', text: 'turn.');
    wire().emit('answer', text: 'One turn.', done: true);
    await t.pump();
    expect(talk.lines.map((l) => l.text), ['Hello?', 'One turn.']);
    audio.drains.first();
    expect(talk.playing, isTrue);
    audio.drains.last();
    expect(talk.phase, TalkPhase.ready);
    expect(talk.playing, isFalse);
    talk.end();
    expect(wire().sent.last, {'type': 'end'});
    expect(talk.lines, isEmpty);
    expect(audio.releases, 1);
  });
  testWidgets('audio survives jitter before transcript and tail after final', (
    t,
  ) async {
    await ready(t);
    talk.type('Who?');
    final chunk = Uint8List.fromList([1, 2, 3, 4]);
    wire().incoming.add(chunk);
    await t.pump();
    expect(talk.phase, TalkPhase.answering);
    audio.drains.last();
    expect(talk.playing, isFalse);
    expect(talk.phase, TalkPhase.answering);
    wire().incoming.add(chunk);
    wire().emit('answer', text: 'Jory.', done: true);
    await t.pump();
    expect(audio.samples.length, 2);
    expect(talk.lines.last.text, 'Jory.');
    audio.drains.last();
    expect(talk.phase, TalkPhase.ready);
    wire().incoming.add(chunk);
    await t.pump();
    expect(audio.samples.length, 3);
    expect(talk.phase, TalkPhase.answering);
    audio.drains.last();
    expect(talk.phase, TalkPhase.ready);
  });
  testWidgets(
    'no audio or input after timeout, cancellation, backgrounding or end',
    (t) async {
      await ready(t);
      audio.permission = Completer<bool>();
      final hearing = talk.speak();
      await t.pump(const Duration(seconds: 8));
      expect(talk.status(w), contains('Nothing was heard'));
      audio.permission!.complete(false);
      await hearing;
      audio.capture!(Uint8List(80));
      expect(talk.microphoneDenied, isFalse);
      expect(wire().sent.last, {'type': 'cancel'});
      talk.type('How?');
      await t.pump(const Duration(seconds: 20));
      expect(talk.status(w), contains('No answer'));
      wire().incoming.add(Uint8List(20));
      wire().emit('answer', text: 'late', done: true);
      await t.pump();
      expect(audio.samples, isEmpty);
      talk.type('Again?');
      wire().emit('answer', text: 'Partial');
      wire().incoming.add(Uint8List(24));
      await t.pump();
      talk.interrupt(background: true);
      expect(talk.lines.last.stopped, isTrue);
      expect(talk.phase, TalkPhase.paused);
      talk.type('no automatic resume');
      expect(wire().sent.last, {'type': 'cancel'});
      talk.resume();
      talk.type('New turn');
      audio.drains.last();
      expect(talk.phase, TalkPhase.thinking);
      talk.end();
      audio.capture!(Uint8List(12));
      expect(wire().sent.last, {'type': 'end'});
    },
  );
  testWidgets('mic refusal allows typing, account refusal never does', (
    t,
  ) async {
    await ready(t);
    audio.permission = Completer<bool>()..complete(false);
    await talk.speak();
    expect(talk.canSpeak, isFalse);
    expect(talk.canType, isTrue);
    talk.type(' Type instead  ');
    expect(wire().sent.last, {'type': 'text', 'text': 'Type instead'});
    wire().emit('denied');
    await t.pump();
    expect(talk.canType, isFalse);
    expect(talk.canSpeak, isFalse);
    expect(talk.status(w), contains("can't hold"));
    expect(wire().incoming.isClosed, isTrue);
  });
  testWidgets('only explicit reconnect reopens, text mode never plays', (
    t,
  ) async {
    await ready(t);
    talk.type('Who?');
    wire().incoming.add(Uint8List(20));
    wire().emit('answer', text: 'Answer', done: true);
    await t.pump();
    talk.choose(false);
    expect(talk.playing, isFalse);
    expect(talk.canType, isTrue);
    wire().emit('dropped');
    await t.pump(const Duration(seconds: 30));
    expect(sockets.length, 1);
    expect(talk.phase, TalkPhase.dropped);
    talk.resume();
    await t.pump();
    expect(sockets.length, 2);
    expect(wire().sent.single, containsPair('replies', 'text'));
    wire().emit('connected');
    await t.pump();
    talk.type('Next');
    wire().incoming.add(Uint8List(100));
    await t.pump();
    expect(audio.samples.length, 1);
    expect(talk.phase, TalkPhase.thinking);
    talk.interrupt();
  });
  testWidgets('delayed link cannot start after dismissal', (t) async {
    final link = Completer<VoiceWire>();
    final socket = Socket();
    final session = Conversation(
      () => link.future,
      audio,
      voiceNamed('Home voice'),
    );
    final opening = session.start(at);
    session.dispose();
    link.complete(socket);
    await opening;
    expect(socket.incoming.isClosed, isTrue);
    expect(socket.sent, isEmpty);
  });
  test(
    'a talk that can act says so and never offers what it cannot do',
    () async {
      final socket = Socket();
      final deeds = VoiceDeeds(
        Hands(),
        VoiceReceipts(
          Api(
            Uri.parse('https://books.test'),
            client: MockClient((_) async => http.Response('{}', 404)),
          ),
        ),
        until: 9,
      );
      final session = Conversation(
        () async => socket,
        audio,
        homeVoice(actions: ['note', 'delete', 'bookmark']),
        deeds: deeds,
      );
      await session.start(at);
      final open = socket.sent.single as Map<String, dynamic>;
      expect((open['tracked'], open['until']), (true, 9));
      expect(open['actions'], ['note', 'bookmark']);
      session.dispose();
    },
  );
  test('text frames follow the contract and unknown ones are ignored', () {
    expect(
      jsonDecode(
        encodeVoice(
          const VoiceOpen(
            bookId: 'b',
            href: 'h',
            offset: 3,
            replies: VoiceReplies.text,
          ),
        ),
      ),
      {
        'type': 'open',
        'bookId': 'b',
        'href': 'h',
        'offset': 3,
        'replies': 'text',
      },
    );
    expect(
      decodeVoice('{"type":"heard","text":"Hi","final":true}'),
      isA<VoiceHeard>().having((m) => m.final_, 'final', true),
    );
    for (final frame in [
      '{"type":"surprise"}',
      '[1]',
      'x',
      '{"type":"denied"}',
    ]) {
      expect(decodeVoice(frame), isNull, reason: frame);
    }
  });
}
