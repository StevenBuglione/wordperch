import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/adding/queue.dart';
import 'package:wordperch_playground/data/adding/shown.dart';

import 'adding_door.dart';
import 'front_library.dart';
import 'phone_tour.dart';

class AddingVisit {
  AddingVisit(this.tour, this.door, this.files, this.queue, this.reader);
  final PhoneTour tour;
  final AddingStandIn door;
  final PaperFiles files;
  final AddingQueue queue;
  final String reader;

  Future<void> pick(List<String> names) async {
    files.next = [for (final name in names) PaperFile(name)];
    await tour.tap('Add books');
    await tour.tester.pump(const Duration(seconds: 2));
    await tour.settle();
  }
}

Future<void> visitAdding(
  WidgetTester tester,
  AddingStandIn door,
  Future<void> Function(AddingVisit visit) body, {
  int books = 30,
  double textScale = 1,
  String appearance = 'DARK',
  String state = 'owner',
  Size screen = const Size(402, 874),
  Map<String, Object?> saga = const {},
  Map<String, Object?> found = const {},
}) {
  final server = FrontServer(
    books == 0 ? [] : FrontServer.shelf(books),
    saga: saga,
    found: found,
  );
  return PhoneTour.run(
    tester,
    screen: screen,
    textScale: textScale,
    appearance: appearance,
    state: state,
    replies: {'*': server.call},
    (tour) async {
      final files = PaperFiles();
      final session = tour.session;
      final queue = AddingQueue(
        door,
        files,
        ShownArrivals(null, 'ada'),
        arrived: session.refresh,
      );
      session.takeBooks(queue);
      await tour.settle();
      await tour.tap('Library');
      await body(AddingVisit(tour, door, files, queue, session.reader.id));
    },
  );
}
