import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/adding/queue.dart';
import 'package:wordperch_playground/data/adding/shown.dart';
import 'package:wordperch_playground/reader/adding/profile_words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

import 'support/adding_door.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('deleting a profile says what happens to added books', (
    tester,
  ) async {
    await PhoneTour.run(tester, (tour) async {
      final door = AddingStandIn(everyone: false);
      final queue = AddingQueue(door, PaperFiles(), ShownArrivals(null, 'ada'));
      tour.session.takeBooks(queue);
      await tour.settle();
      Future<String> words() async => (await deleteProfileWords(
        tester.element(find.byType(Scaffold).first),
        tour.session,
      ))(const ReaderStrings('en'));
      expect(await words(), endsWith('every book stay as they are.'));
      await queue.add([PaperFile('river.epub'), PaperFile('hill.epub')]);
      await tester.pump(const Duration(seconds: 2));
      expect(await words(), endsWith('Books only you can see are deleted.'));
      await queue.show(queue.arrivals.first.key, everyone: true);
      expect(await words(), endsWith('Books you shared stay in the library.'));
      expect(await words(), contains('Books only you can see are deleted.'));
      door.reachable = false;
      expect(await words(), contains('Books only you can see are deleted.'));
      door.reachable = true;
      await tester.pump(const Duration(seconds: 40));
    }, screen: const Size(402, 874));
  });
}
