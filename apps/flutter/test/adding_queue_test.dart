import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/adding/queue.dart';
import 'package:wordperch_playground/data/adding/shown.dart';
import 'package:wordperch_playground/domain/arrival.dart';

import 'queue_fixture.dart';
import 'support/adding_door.dart';

const _owner = 'http://sample.reader.ada';

class _Desk {
  _Desk(this.time, this.door, {PaperFiles? files, MemoryStore? store})
    : files = files ?? PaperFiles(),
      store = store ?? MemoryStore() {
    queue = AddingQueue(
      door,
      this.files,
      ShownArrivals(this.store, _owner),
      arrived: () => told++,
    );
  }
  final WidgetTester time;
  final AddingStandIn door;
  final PaperFiles files;
  final MemoryStore store;
  late final AddingQueue queue;
  int told = 0;

  Arrival get only => queue.arrivals.single;

  Future<void> pick(List<PaperFile> chosen) {
    files.next = chosen;
    return go(files.choose().then(queue.add));
  }

  Future<void> go(Future<void> work) {
    unawaited(work);
    return time.pump();
  }
}

void _run(
  String what,
  AddingStandIn Function() door,
  Future<void> Function(_Desk desk, WidgetTester time) body,
) => testWidgets(what, (time) async {
  final desk = await _open(time, door());
  await body(desk, time);
  await _close(desk);
});

Future<_Desk> _open(
  WidgetTester time,
  AddingStandIn door, {
  PaperFiles? files,
  MemoryStore? store,
}) async {
  final desk = _Desk(time, door, files: files, store: store);
  await desk.go(desk.queue.start());
  return desk;
}

Future<void> _close(_Desk desk) async {
  desk.queue.dispose();
  await desk.time.pump(const Duration(minutes: 1));
}

void main() {
  _run('a book goes over in parts and is read', AddingStandIn.new, (
    desk,
    time,
  ) async {
    final file = PaperFile('river.epub', 2500000);
    await desk.pick([file]);
    expect(desk.door.said.where((s) => s.startsWith('send')), [
      'send a1 0 1048576',
      'send a1 1048576 1048576',
      'send a1 2097152 402848',
    ]);
    expect(desk.only.stage, ArrivalStage.checking);
    expect(file.forgotten, isFalse);
    await time.pump(const Duration(seconds: 2));
    expect(file.forgotten, isTrue);
    expect(desk.only.stage, ArrivalStage.added);
    expect(desk.only.book!.title, 'river');
    expect(desk.told, 1);
    expect(desk.queue.cards.single.single, isTrue);
  });

  _run('no more than two books go over at once', AddingStandIn.new, (
    desk,
    time,
  ) async {
    desk.door.wait = () => Future.delayed(const Duration(milliseconds: 50));
    await desk.pick([for (var i = 0; i < 20; i++) PaperFile('book $i.epub')]);
    await time.pump(const Duration(minutes: 1));
    expect(desk.door.atOnce, 2);
    final batch = desk.queue.cards.single;
    expect(batch.items.map((item) => item.name), [
      for (var i = 0; i < 20; i++) 'book $i',
    ]);
    expect(batch.shelved, 20);
    expect(batch.settled, isTrue);
  });

  _run(
    'files that can’t be books never leave the phone',
    () => AddingStandIn(limits: const AddingLimits(bytes: 1000)),
    (desk, time) async {
      await desk.pick([
        PaperFile('holiday.jpg', 10),
        PaperFile('atlas.pdf', 1001),
        PaperFile('nothing.epub', 0),
        PaperFile('good.epub', 1000),
      ]);
      expect(desk.queue.arrivals.map((item) => item.problem), [
        ArrivalProblem.unsupported,
        ArrivalProblem.tooLarge,
        ArrivalProblem.empty,
        null,
      ]);
      expect(desk.door.said.where((s) => s.startsWith('announce')), [
        'announce good.epub',
      ]);
    },
  );

  _run('a server out of reach is waited for', AddingStandIn.new, (
    desk,
    time,
  ) async {
    desk.door.reachable = false;
    await desk.pick([PaperFile('river.epub')]);
    expect(desk.only.stage, ArrivalStage.paused);
    await time.pump(const Duration(minutes: 5));
    expect(desk.only.stage, ArrivalStage.paused);
    desk.door.reachable = true;
    await time.pump(const Duration(seconds: 31));
    expect(desk.queue.away, isFalse);
    expect(desk.only.stage, ArrivalStage.added);
  });

  _run(
    'an upload that moved goes on where the server is',
    () {
      return AddingStandIn()..moved = 2;
    },
    (desk, time) async {
      await desk.pick([PaperFile('river.epub')]);
      await time.pump(const Duration(seconds: 2));
      expect(desk.only.stage, ArrivalStage.added);
      expect(desk.door.said, contains('read a1'));
    },
  );

  for (final (moment, passed, first) in [
    ('announced', 500, 'announce river.epub'),
    ('sent', 1500, 'send a1 0 1048576'),
  ]) {
    _run(
      'a book stopped while it is $moment leaves the server',
      () {
        return AddingStandIn()
          ..wait = () => Future.delayed(const Duration(seconds: 1));
      },
      (desk, time) async {
        final file = PaperFile('river.epub');
        await desk.pick([file]);
        await time.pump(Duration(milliseconds: passed));
        expect(desk.door.said.last, first);
        await desk.go(desk.queue.stop([desk.only.key]));
        expect(desk.queue.arrivals, isEmpty);
        expect(desk.queue.cards, isEmpty);
        expect(file.forgotten, isTrue);
        await desk.go(desk.queue.look());
        await time.pump(const Duration(seconds: 10));
        expect(desk.queue.arrivals, isEmpty);
        expect(desk.door.items, isEmpty);
        expect(desk.door.said.where((s) => s.startsWith('remove')), [
          'remove a1',
        ]);
      },
    );
  }

  _run(
    'a stop out of reach is told to the server later',
    () {
      return AddingStandIn()
        ..wait = () => Future.delayed(const Duration(seconds: 1));
    },
    (desk, time) async {
      await desk.pick([PaperFile('river.epub')]);
      await time.pump(const Duration(milliseconds: 1500));
      desk.door.reachable = false;
      await desk.go(desk.queue.stop([desk.only.key]));
      await time.pump(const Duration(seconds: 20));
      expect(desk.door.items, hasLength(1));
      expect(desk.queue.cards, isEmpty);
      desk.door.reachable = true;
      await time.pump(const Duration(seconds: 40));
      await time.pump(const Duration(seconds: 5));
      expect(desk.door.items, isEmpty);
      expect(desk.queue.away, isFalse);
    },
  );

  _run(
    'a book that got there before the stop stays',
    () {
      return AddingStandIn()
        ..wait = () => Future.delayed(const Duration(seconds: 1));
    },
    (desk, time) async {
      await desk.pick([PaperFile('river.epub', 1000)]);
      await time.pump(const Duration(milliseconds: 1500));
      await desk.go(desk.queue.stop([desk.only.key]));
      expect(desk.queue.cards, isEmpty);
      await time.pump(const Duration(seconds: 10));
      expect(desk.door.said.where((s) => s.startsWith('remove')), isEmpty);
      expect(desk.queue.cards.single.items.single.stage, ArrivalStage.added);
    },
  );

  _run(
    'stopping the rest keeps what is on the shelf',
    () {
      return AddingStandIn()
        ..wait = () => Future.delayed(const Duration(milliseconds: 300));
    },
    (desk, time) async {
      final files = [for (var i = 0; i < 9; i++) PaperFile('book $i.epub')];
      await desk.pick(files);
      for (var i = 0; desk.queue.cards.single.shelved == 0; i++) {
        await time.pump(const Duration(milliseconds: 100));
        expect(i, lessThan(200));
      }
      await desk.go(
        desk.queue.stop([for (final item in desk.queue.arrivals) item.key]),
      );
      await time.pump(const Duration(seconds: 20));
      final left = desk.queue.cards.single;
      expect(left.settled, isTrue);
      expect(left.shelved, inInclusiveRange(1, 4));
      expect(desk.door.items, hasLength(left.shelved));
      expect(files.every((file) => file.forgotten), isTrue);
    },
  );

  _run(
    'a book being looked up is watched until it is done, then left alone',
    () => AddingStandIn(
      landings: const {
        'river.epub': Landing(lookup: BookLookup(BookIdentity.looking)),
      },
    ),
    (desk, time) async {
      await desk.pick([PaperFile('river.epub')]);
      await time.pump(const Duration(seconds: 2));
      expect(desk.only.readable, isTrue);
      expect(desk.only.looking, isTrue);
      await time.pump(const Duration(minutes: 5));
      desk.door.learn('a1', const BookLookup(BookIdentity.certain));
      await time.pump(const Duration(seconds: 31));
      expect(desk.only.lookup!.identity, BookIdentity.certain);
      await time.pump(const Duration(minutes: 2));
      final asked = desk.door.said.length;
      await time.pump(const Duration(minutes: 5));
      expect(desk.door.said.length, asked);
      await desk.queue.lookAgain(desk.only.key);
      expect(desk.only.looking, isTrue);
      desk.door.learn('a1', const BookLookup(BookIdentity.unknown));
      await time.pump(const Duration(seconds: 4));
      expect(desk.only.lookup!.identity, BookIdentity.unknown);
    },
  );

  testWidgets('a closed app goes on with what it kept', (time) async {
    final door = AddingStandIn(), files = PaperFiles(), store = MemoryStore();
    final first = await _open(time, door, files: files, store: store);
    door.wait = () => Future.delayed(const Duration(seconds: 1));
    await first.pick([PaperFile('river.epub'), PaperFile('hill.epub')]);
    await time.pump(const Duration(milliseconds: 2500));
    await _close(first);
    await time.pump(const Duration(seconds: 5));
    expect(door.items.values.first.stage, ArrivalStage.sending);
    door.wait = null;
    final second = await _open(time, door, files: files, store: store);
    await time.pump(const Duration(seconds: 5));
    expect(second.queue.cards.single.shelved, 2);
    expect(second.queue.arrivals, hasLength(2));
    await _close(second);
  });

  testWidgets('where nothing was kept, the same file has to be chosen again', (
    time,
  ) async {
    final door = AddingStandIn(), store = MemoryStore();
    final first = await _open(time, door, store: store);
    door.wait = () => Future.delayed(const Duration(seconds: 1));
    await first.pick([PaperFile('river.epub')]);
    await time.pump(const Duration(milliseconds: 2500));
    await _close(first);
    await time.pump(const Duration(seconds: 5));
    door.wait = null;
    final second = await _open(time, door, store: store);
    final item = second.only;
    expect(item.stage, ArrivalStage.needsFile);
    late bool same;
    await second.go(
      second.queue
          .resume(item.key, PaperFile('hill.epub'))
          .then((found) => same = found),
    );
    expect(same, isFalse);
    await second.go(
      second.queue
          .resume(item.key, PaperFile('river.epub'))
          .then((found) => same = found),
    );
    await time.pump(const Duration(seconds: 2));
    expect(same, isTrue);
    expect(second.only.stage, ArrivalStage.added);
    await _close(second);
  });

  _run(
    'a full server can be tried again and keeps the file until then',
    () => AddingStandIn(
      landings: const {
        'river.epub': Landing(problem: ArrivalProblem.noSpace, retry: true),
      },
    ),
    (desk, time) async {
      final file = PaperFile('river.epub');
      await desk.pick([file]);
      await time.pump(const Duration(seconds: 2));
      final failed = desk.only;
      expect(failed.problem, ArrivalProblem.noSpace);
      await desk.go(desk.queue.retry(failed.key));
      expect(desk.only.key, '${failed.place.next}');
      expect(desk.door.said, contains('remove a1'));
      expect(desk.queue.cards.single.items, hasLength(1));
      expect(desk.queue.holds(desk.only.key), isTrue);
    },
  );

  _run(
    'a card stays until it is put away or the book is opened',
    AddingStandIn.new,
    (desk, time) async {
      await desk.pick([PaperFile('river.epub')]);
      await time.pump(const Duration(seconds: 2));
      final book = desk.only.book!.id;
      await desk.go(desk.queue.opened('another'));
      expect(desk.queue.cards, hasLength(1));
      await desk.go(desk.queue.opened(book));
      expect(desk.queue.cards, isEmpty);
      expect(desk.queue.ofBook(book), isNotNull);
    },
  );

  _run(
    'a question put away waits with the book',
    () => AddingStandIn(
      landings: const {
        'river.epub': Landing(
          question: BookQuestion('q1', QuestionAbout.series, [
            BookChoice('c1', 'The Harbour Novels'),
          ]),
          answered: ArrivalFit([
            FitChange(FitKind.series, 'The Harbour Novels', number: 3),
          ], undo: true),
        ),
      },
    ),
    (desk, time) async {
      await desk.pick([PaperFile('river.epub')]);
      await time.pump(const Duration(seconds: 2));
      await desk.go(desk.queue.putAway(desk.queue.cards.single.id));
      expect(desk.queue.cards, isEmpty);
      final item = desk.queue.ofBook(desk.only.book!.id)!;
      expect(item.asks, isTrue);
      await desk.go(
        desk.queue.answer(item.key, choice: item.question!.choices.first),
      );
      expect(desk.only.asks, isFalse);
      expect(desk.only.fit!.told!.name, 'The Harbour Novels');
      await desk.go(desk.queue.undo(item.key));
      expect(desk.only.fit, isNull);
      expect(desk.only.readable, isTrue);
    },
  );

  _run(
    'a book removed elsewhere while it is sent just goes',
    () {
      return AddingStandIn()
        ..wait = () => Future.delayed(const Duration(seconds: 1));
    },
    (desk, time) async {
      await desk.pick([PaperFile('river.epub')]);
      await time.pump(const Duration(milliseconds: 1500));
      desk.door.items.clear();
      await time.pump(const Duration(seconds: 5));
      expect(desk.queue.arrivals, isEmpty);
    },
  );

  testWidgets('the newest card stays on top after a restart', (time) async {
    final door = AddingStandIn(), files = PaperFiles(), store = MemoryStore();
    door.checked = false;
    final first = await _open(time, door, files: files, store: store);
    for (final name in ['river', 'hill', 'quay']) {
      await first.pick([PaperFile('$name.epub')]);
      await time.pump(const Duration(seconds: 1));
    }
    List<String> names(_Desk desk) => [
      for (final card in desk.queue.cards) card.items.single.name,
    ];
    expect(names(first), ['river', 'hill', 'quay']);
    await _close(first);
    final second = await _open(time, door, files: files, store: store);
    expect(names(second), ['river', 'hill', 'quay']);
    await _close(second);
  });

  _run(
    'a book that can be tried again can also be stopped',
    () => AddingStandIn(
      landings: const {
        'river.epub': Landing(problem: ArrivalProblem.server, retry: true),
      },
    ),
    (desk, time) async {
      await desk.pick([PaperFile('river.epub')]);
      await time.pump(const Duration(seconds: 2));
      expect(desk.only.failed, isTrue);
      await desk.go(desk.queue.stop([desk.only.key]));
      await time.pump(const Duration(seconds: 1));
      expect(desk.queue.cards, isEmpty);
      expect(desk.door.items, isEmpty);
    },
  );

  _run('adding more clears what is finished', AddingStandIn.new, (
    desk,
    time,
  ) async {
    await desk.pick([PaperFile('river.epub')]);
    await time.pump(const Duration(seconds: 2));
    await desk.pick([PaperFile('hill.epub')]);
    expect(desk.queue.cards.single.items.single.name, 'hill');
    expect(desk.queue.arrivals, hasLength(2));
  });

  _run('a book taken away elsewhere is gone here', AddingStandIn.new, (
    desk,
    time,
  ) async {
    await desk.pick([PaperFile('river.epub')]);
    await time.pump(const Duration(seconds: 2));
    desk.door.items.clear();
    await desk.go(desk.queue.look());
    expect(desk.queue.arrivals, isEmpty);
  });

  _run(
    'someone who may not add is offered nothing',
    () => AddingStandIn(mayAdd: false),
    (desk, time) async => expect(desk.queue.mayAdd, isFalse),
  );
}
