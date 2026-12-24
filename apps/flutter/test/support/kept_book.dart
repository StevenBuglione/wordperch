import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/listening_stage.dart';
import 'package:wordperch_playground/reader/mini_player.dart';

import 'phone_tour.dart';

Future<void> keepListening(PhoneTour tour) async {
  final tester = tour.tester;
  await tester.binding.handlePopRoute();
  await tour.settle(20);
  await tour.tap('Listen');
  await tour.settle(30);
  tester.widget<ListeningStage>(find.byType(ListeningStage)).minimize();
  await tour.settle(20);
  await tour.tap('Library');
  await tour.settle(24);
  expect(find.byType(MiniPlayer).hitTestable(), findsOneWidget);
}
