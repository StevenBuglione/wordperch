import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/couch/grid.dart';
import 'package:wordperch_playground/ui/couch/lane.dart';

import 'support/couch.dart';

const _columns = 6;

void main() {
  final built = <int>[];
  setUp(built.clear);

  Future<Couch> open(WidgetTester tester) async {
    final couch = await Couch.page(
      tester,
      CustomScrollView(
        slivers: [
          const SliverToBoxAdapter(child: SizedBox(height: 160)),
          CouchGrid(
            memory: 'grid',
            first: true,
            count: 600,
            columns: _columns,
            height: 300,
            name: (i) => 'Book $i',
            open: (_) {},
            cell: (_, index) {
              built.add(index);
              return const SizedBox.expand();
            },
          ),
        ],
      ),
    );
    built.clear();
    return couch;
  }

  testWidgets('a step builds only the two books whose light changes', (
    tester,
  ) async {
    final couch = await open(tester);
    await couch.press(LogicalKeyboardKey.arrowRight);
    expect(couch.focused, 'Book 1');
    expect(built, unorderedEquals([0, 1]));
  });

  testWidgets('scrolling builds only the books that come into reach', (
    tester,
  ) async {
    final couch = await open(tester);
    await couch.press(LogicalKeyboardKey.arrowDown, 6);
    expect(couch.focused, 'Book ${6 * _columns}');
    for (final index in built.toSet()) {
      expect(
        built.where((one) => one == index).length,
        lessThanOrEqualTo(3),
        reason: 'Book $index was built again while the page moved',
      );
    }
    built.clear();
    await couch.hold(LogicalKeyboardKey.arrowDown, 40);
    await couch.settle();
    expect(couch.lit, hasLength(1));
    expect(built.length, lessThanOrEqualTo(built.toSet().length * 2));
  });

  testWidgets('a row builds only the two books whose light changes', (
    tester,
  ) async {
    final couch = await Couch.page(
      tester,
      Align(
        alignment: Alignment.topLeft,
        child: CouchShelf(
          memory: 'row',
          first: true,
          count: 40,
          width: 200,
          height: 300,
          name: (i) => 'Book $i',
          open: (_) {},
          cell: (_, index) {
            built.add(index);
            return const SizedBox.expand();
          },
        ),
      ),
    );
    built.clear();
    await couch.press(LogicalKeyboardKey.arrowRight);
    expect(couch.focused, 'Book 1');
    expect(built, unorderedEquals([0, 1]));
  });
}
