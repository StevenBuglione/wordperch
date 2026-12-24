import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/catch_up.dart';

CatchUpSize back(
  Duration away, {
  Duration read = const Duration(hours: 4),
  BookOpening opening = BookOpening.resumed,
  bool tells = true,
}) => ReturnToBook(away: away, read: read, opening: opening, tells: tells).size;

void main() {
  test('the gap decides how much the reader is told', () {
    expect(back(const Duration(hours: 14)), CatchUpSize.nothing);
    expect(back(const Duration(days: 5)), CatchUpSize.line);
    expect(back(const Duration(days: 42)), CatchUpSize.leaf);
  });

  test('someone who has hardly begun has little to forget', () {
    const weeks = Duration(days: 42);
    expect(back(weeks, read: const Duration(minutes: 4)), CatchUpSize.nothing);
    expect(back(weeks, read: const Duration(minutes: 25)), CatchUpSize.line);
  });

  test('it stays away from every opening that is not a return', () {
    for (final opening in BookOpening.values) {
      expect(
        back(const Duration(days: 42), opening: opening),
        opening == BookOpening.resumed ? CatchUpSize.leaf : CatchUpSize.nothing,
      );
    }
    expect(back(const Duration(days: 42), tells: false), CatchUpSize.nothing);
  });

  const kept = (chapter: 23, offset: 260), from = (chapter: 23, offset: 0);
  const start = KeptSpot.lookingBack(kept: kept, from: from);

  test('looking back saves nothing until the reader is past their place', () {
    expect(start.toSave, isNull);
    expect(start.kept, kept);
    final near = start.turnedTo((chapter: 23, offset: 240));
    expect(near.toSave, isNull);
    expect(near.kept, kept);
    final past = near.turnedTo((chapter: 23, offset: 900));
    expect(past.toSave, (chapter: 23, offset: 900));
  });

  test('turning back from there never moves the place either', () {
    final before = start.turnedTo((chapter: 22, offset: 9000));
    expect(before.toSave, isNull);
    expect(before.kept, kept);
  });

  test('reading on elsewhere wins over a page that only looks back', () {
    const there = (chapter: 25, offset: 40);
    final moved = start.movedElsewhere(there);
    expect(moved.toSave, isNull);
    expect(moved.kept, there);
    expect(moved.shown, from);
    expect(moved.offersElsewhere, isTrue);
    final on = moved.turnedTo((chapter: 23, offset: 900));
    expect(on.toSave, isNull);
    expect(on.kept, there);
    expect(moved.goElsewhere().toSave, there);
  });

  test('an older place from another device changes nothing', () {
    expect(start.movedElsewhere((chapter: 20, offset: 0)), same(start));
  });

  test('the page begins again at the start of a paragraph', () {
    final text = ['a' * 300, 'b' * 90, 'c' * 400].join('\n\n');
    expect(breakBefore(text, 394 + 200), 394);
    expect(breakBefore(text, 394 + 20), 0);
    expect(breakBefore('x' * 50, 50), 0);
    expect(breakBefore('${'a' * 5000}\n\nbbb', 5002), 5002);
  });

  test('the first paragraph of a chapter begins again at its heading', () {
    final text = 'Chapter X\n\n${'a' * 400}';
    expect(breakBefore(text, 200, heading: 11), 0);
    expect(breakBefore(text, 200), 11);
  });

  test('a very long paragraph begins again at a sentence', () {
    final long = '${'word ' * 300}end. ${'next ' * 50}stop. Then more';
    final place = long.indexOf('Then');
    expect(breakBefore(long, place), long.indexOf('next'));
  });
}
