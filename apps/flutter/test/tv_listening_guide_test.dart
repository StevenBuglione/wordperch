import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/focus/remote.dart';
import 'package:wordperch_playground/reader/tv_listening_guide.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  const select = LogicalKeyboardKey.select,
      down = LogicalKeyboardKey.arrowDown,
      right = LogicalKeyboardKey.arrowRight,
      left = LogicalKeyboardKey.arrowLeft;
  for (final restricted in [false, true]) {
    testWidgets(
      'Remote tools keep the player and respect Ask access, restricted $restricted',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = const Size(1920, 1080);
        addTearDown(t.view.reset);
        final api = restricted
            ? fixture(tv: true, ask: false)
            : StudioLibrary('missing').open(tv: true);
        addTearDown(api.close);
        await t.pumpWidget(ReaderApplication(api));
        await t.pumpAndSettle();
        Future<void> keys(List<LogicalKeyboardKey> keys) async {
          for (final key in keys) {
            await t.sendKeyEvent(key);
            await t.pumpAndSettle();
          }
        }

        Future<void> back() async {
          await t.binding.handlePopRoute();
          await t.pumpAndSettle();
        }

        String? focus() => FocusManager.instance.primaryFocus?.debugLabel;
        await keys([down, select, down, left, left, select]);
        expect(focus(), 'play');
        final player = t
            .widget<RemotePlayer>(find.byType(RemotePlayer))
            .listen!
            .player;
        final at = player.r.offset;
        expect(button('X-Ray'), restricted ? findsNothing : findsOneWidget);
        expect(
          button('Ask about this page'),
          restricted ? findsNothing : findsOneWidget,
        );
        await keys([down, down, right, right]);
        expect(focus(), 'contents');
        await keys([select]);
        expect(find.text('Bookmarks'), findsOneWidget);
        await back();
        expect(focus(), 'contents');
        if (!restricted) {
          await keys([right, right, select]);
          final guide = find.byType(TvListeningGuide);
          expect(t.widget<TvListeningGuide>(guide).player, same(player));
          expect(find.text('Mara'), findsOneWidget);
          expect(t.getCenter(button('Play').hitTestable()).dx, closeTo(960, 1));
          await keys([select]);
          expect(button('Back to X-Ray'), findsOneWidget);
          await back();
          expect(guide, findsOneWidget);
          await back();
          expect(focus(), 'xray');
          await keys([select, select]);
          expect(button('Back to X-Ray'), findsOneWidget);
          await keys([LogicalKeyboardKey.escape]);
          expect(button('Back to X-Ray'), findsNothing);
          expect(guide, findsOneWidget);
          await keys([LogicalKeyboardKey.escape]);
          expect(guide, findsNothing);
          expect(focus(), 'xray');
        }
        expect(player.r.offset, at);
        expect(player.playing, isFalse);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
}
