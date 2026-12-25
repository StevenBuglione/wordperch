import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/data/voice_wire.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';

import 'support/voice.dart';

void main() {
  late Socket wire;
  late Conversation talk;

  setUp(() {
    wire = Socket();
    talk = Conversation(
      () async => wire,
      Device(),
      voiceNamed('Home voice', id: 'server'),
      now: () => 0,
    );
  });
  tearDown(() => talk.dispose());

  Future<void> begin(WidgetTester t, {bool? first}) async {
    await talk.start((
      bookId: 'book',
      href: 'chapter',
      offset: 4,
    ), purpose: VoicePurpose.catchUp);
    wire.say({
      'type': 'connected',
      'numbered': true,
      'live': true,
      'purpose': 'catchUp',
      'speaksFirst': ?first,
    });
    await t.pump();
  }

  testWidgets('a call says why it starts and from which place', (t) async {
    await begin(t, first: true);
    final open = wire.sent.first as Json;
    expect(open['purpose'], 'catchUp');
    expect((open['href'], open['offset']), ('chapter', 4));
    expect(talk.waitsFor, isNull);
  });

  testWidgets('a voice that can’t speak first leaves the reader to begin', (
    t,
  ) async {
    await begin(t, first: false);
    expect(talk.waitsFor, VoicePurpose.catchUp);
    wire.say({'type': 'speaking', 'answer': 1});
    wire.say({'type': 'answer', 'answer': 1, 'text': 'So.', 'final': false});
    await t.pump();
    expect(talk.waitsFor, isNull);
    talk.end();
  });

  testWidgets('a finished recap ends the call and isn’t a lost line', (
    t,
  ) async {
    final ends = <VoicePlace?>[];
    talk.finished = ends.add;
    await begin(t, first: true);
    wire.say({'type': 'ended', 'reason': 'finished', 'seconds': 40});
    await t.pump();
    expect(ends, [null]);
    expect(talk.phase, isNot(TalkPhase.dropped));
  });

  testWidgets('going on reading hands over the place', (t) async {
    final ends = <VoicePlace?>[];
    talk.finished = ends.add;
    await begin(t, first: true);
    wire.say({
      'type': 'ended',
      'reason': 'reading',
      'seconds': 40,
      'place': {'href': 'chapter', 'offset': 9},
    });
    await t.pump();
    expect((ends.single!.href, ends.single!.offset), ('chapter', 9));
  });
}
