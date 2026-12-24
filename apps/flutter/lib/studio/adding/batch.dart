import '../front/books.dart';
import 'arrival.dart';
import 'samples.dart';

enum Slot { waiting, coming, there, asks, refused }

class BatchItem {
  const BatchItem(this.slot, {this.book, this.arrival});
  final Slot slot;
  final FrontBook? book;
  final Arrival? arrival;
}

class Batch {
  const Batch(this.items);
  final List<BatchItem> items;

  int count(Slot slot) => items.where((item) => item.slot == slot).length;
  int get shelved => count(Slot.there) + count(Slot.asks);
  bool get done => count(Slot.waiting) + count(Slot.coming) == 0;
  List<Arrival> get asking => [
    for (final item in items)
      if (item.slot == Slot.asks) item.arrival!,
  ];
  List<Arrival> get refused => [
    for (final item in items)
      if (item.slot == Slot.refused) item.arrival!,
  ];

  Batch upTo(int here) => Batch([
    for (final (i, item) in items.indexed)
      i < here
          ? item
          : i < here + 3
          ? const BatchItem(Slot.coming)
          : const BatchItem(Slot.waiting),
  ]);
}

const _good = [
  room,
  moby,
  pride,
  innocence,
  northSouth,
  gatsby,
  awakening,
  callWild,
  timeMachine,
  lighthouse,
  dorian,
  dracula,
  middlemarch,
  crusoe,
  aeneid,
];

final twenty = Batch([
  for (final book in _good.take(4)) BatchItem(Slot.there, book: book),
  BatchItem(Slot.asks, book: poemsBare, arrival: whichBook),
  for (final book in _good.skip(4).take(3)) BatchItem(Slot.there, book: book),
  const BatchItem(Slot.refused, arrival: shopLocked),
  BatchItem(Slot.there, book: crossing),
  BatchItem(Slot.asks, book: smallHours, arrival: whichAuthor),
  for (final book in _good.skip(7).take(5)) BatchItem(Slot.there, book: book),
  BatchItem(Slot.asks, book: glassQuay, arrival: whichSeries),
  for (final book in _good.skip(12)) BatchItem(Slot.there, book: book),
]);
