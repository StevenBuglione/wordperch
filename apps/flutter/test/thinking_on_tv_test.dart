import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/reader/chat/message.dart';
import 'package:wordperch_playground/reader/couch/talk.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/thinking/line.dart';

import 'support/phone_tour.dart';

const _asked = 'Who drew the second map?';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (language, waiting, thinking, reading) in [
    ('en', 'Waiting for its turn', 'Thinking…', 'Reading chapter 3'),
    ('es', 'Esperando su turno', 'Pensando…', 'Leyendo el capítulo 3'),
  ]) {
    testWidgets('a TV says in one line what is happening, $language', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        tv: true,
        screen: const Size(1920, 1080),
        edges: FakeViewPadding.zero,
        (tour) async {
          await tour.visit(['ask', tour.book.id]);
          StyleScope.of(
            tester.element(find.byType(CouchTalk).last),
          )!.change((settings) => settings.setLanguage(language));
          await tour.settle(20);
          tester.state<CouchTalkState>(find.byType(CouchTalk).last).ask(_asked);
          await tour.settle(20);
          final talk = tester.widget<CouchTalk>(find.byType(CouchTalk).last);
          final state = talk.session.activity!.state;
          Future<String> line(Json event) async {
            state.apply(event);
            tester.element(find.byType(CouchTalk).last).markNeedsBuild();
            await tester.pump(const Duration(milliseconds: 100));
            return tester.widget<StepsLine>(find.byType(StepsLine)).label;
          }

          Json task(String status) => {
            'type': 'task',
            'task': {
              'id': 't',
              'kind': 'ask',
              'title': 'Ask',
              'status': status,
              'startedAt': 1,
              'steps': <Json>[],
            },
          };
          Json step(String label, String state) => {
            'type': 'tool',
            'id': 't',
            'call': {
              'callId': 'a',
              'tool': 'get_chapter',
              'label': label,
              'state': state,
            },
          };
          talk.chat.thread!['liveTask'] = 't';
          expect(await line(task('queued')), waiting);
          expect(await line(task('running')), thinking);
          expect(
            await line({
              'type': 'reasoning',
              'id': 't',
              'delta': 'Jory says there were two sheets. ',
              'source': 'raw',
            }),
            thinking,
          );
          expect(await line(step('Reading chapter 3', 'running')), reading);
          expect(await line(step('Read chapter 3', 'done')), thinking);
          expect(find.byType(ThinkingLine), findsNothing);
          expect(find.textContaining('two sheets'), findsNothing);
          talk.chat.thread!.remove('liveTask');
          await tour.settle(10);
        },
      );
    });
  }
}
