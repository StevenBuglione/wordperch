import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/voice_quality.dart';
import 'package:wordperch_playground/reader/voice/call_sound.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';

import 'reader_voice_test.dart' show homeVoice;
import 'support/voice.dart';

class Pocket extends Device implements SoundRoutes {
  @override
  int moves = 3;
}

void main() {
  test('a call counts how often its sound moved, once per call', () async {
    final pocket = Pocket();
    final sound = CallSound(pocket);
    final told = <int>[];
    final sockets = <Socket>[];
    final talk = Conversation(
      () async {
        sockets.add(Socket());
        return sockets.last;
      },
      sound.line(),
      homeVoice(),
      measured: (_, moves) => told.add(moves),
    );
    await talk.start(null);
    pocket.moves += 2;
    await talk.hangUp();
    expect(told, [2]);
    talk.dispose();
    await sound.close();
    expect(told, [2]);
  });

  test('a phone that tells no moves counts none', () {
    final sound = CallSound(Device());
    expect((sound.line() as SoundRoutes).moves, 0);
  });
}
