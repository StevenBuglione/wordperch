import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/domain/narration.dart';

import 'support/couch.dart';
import 'support/reads_aloud.dart';

const story = 'The first line is short. The second one goes on for a while.';

void main() {
  void home(
    String name,
    Future<void> Function(Couch couch, Voice voice, List<String> asked) body, {
    bool started = true,
    Map<String, String> settings = const {},
  }) => testWidgets(name, (tester) async {
    final voice = Voice(tester), asked = <String>[];
    http.Response? reply(http.BaseRequest request) {
      asked.add('${request.method} ${request.url.path}');
      if (request.method != 'GET') return null;
      final path = request.url.path;
      final Object? answer = path.endsWith('/progress')
          ? started
                ? {'href': 'b', 'offset': 25, 'revision': 3}
                : null
          : path.contains('/display/editions/') && path.endsWith('/section')
          ? {
              'href': 'b',
              'text': story,
              'length': story.length,
              'sha256': sha256.convert(utf8.encode(story)).toString(),
            }
          : null;
      return answer == null
          ? null
          : http.Response(
              jsonEncode(answer),
              200,
              headers: {'content-type': 'application/json'},
            );
    }

    await Couch.app(
      tester,
      (couch) async {
        await couch.settle(20);
        await body(couch, voice, asked);
      },
      replies: {'*': reply},
      settings: settings,
    );
  });

  home('Home gets the voice and the next sentence ready, in silence', (
    couch,
    voice,
    asked,
  ) async {
    expect(voice.calls, containsAll(['warm', 'ready']));
    expect(voice.prepared.toSet(), {'The second one goes on for a while.'});
    expect(voice.said, isEmpty);
    expect(asked.where((one) => one.endsWith('/open')), isEmpty);
    expect(
      asked.where((one) => one.startsWith('PUT') && one.endsWith('/progress')),
      isEmpty,
    );
    expect(asked.where((one) => one.contains('recap')), isEmpty);
  });

  home('a book that was never opened only wakes the voice', (
    couch,
    voice,
    asked,
  ) async {
    expect(voice.calls, contains('warm'));
    expect(voice.prepared, isEmpty);
    expect(voice.said, isEmpty);
  }, started: false);

  home("a reader who chose the server's voice wakes nothing here", (
    couch,
    voice,
    asked,
  ) async {
    expect(voice.calls, isEmpty);
  }, settings: {'listen.voice': 'wordperch-speech:one/two'});

  home('coming back to WordPerch gets the voice ready again', (
    couch,
    voice,
    asked,
  ) async {
    voice.calls.clear();
    final binding = couch.tester.binding;
    for (final state in [
      AppLifecycleState.inactive,
      AppLifecycleState.hidden,
      AppLifecycleState.paused,
    ]) {
      binding.handleAppLifecycleStateChanged(state);
    }
    await couch.tester.pump(const Duration(seconds: 2));
    expect(voice.calls, isEmpty);
    for (final state in [
      AppLifecycleState.hidden,
      AppLifecycleState.inactive,
      AppLifecycleState.resumed,
    ]) {
      binding.handleAppLifecycleStateChanged(state);
    }
    await couch.settle(20);
    expect(voice.calls, containsAll(['warm', 'ready']));
    expect(voice.said, isEmpty);
  });

  test('the rest of a sentence starts at the word the reader is at', () {
    final track = NarrationTrack(story);
    expect(track.rest(0), (start: 0, end: 24));
    expect(track.rest(10), (start: 10, end: 24));
    expect(track.rest(story.length), isNull);
  });
}
