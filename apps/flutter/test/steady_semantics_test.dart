import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

final _moment = RegExp(
  r'(?:(?:Today|[A-Z][a-z]{2} \d{1,2}(?:, \d{4})?), )?\d{1,2}:\d{2}\s[AP]M',
);

List<String> _readOut(WidgetTester tester) {
  final found = <String>[];
  void look(SemanticsNode node) {
    final data = node.getSemanticsData();
    final timeless = data.label.replaceAll(_moment, 'a time');
    final place = timeless == data.label ? '${node.rect} ' : '';
    found.add('$place$timeless ${data.flagsCollection}');
    node.visitChildren((child) {
      look(child);
      return true;
    });
  }

  final owner = tester.binding.renderViews.first.owner!.semanticsOwner!;
  look(owner.rootSemanticsNode!);
  return found;
}

class _FailsOnce extends LeafRenderObjectWidget {
  const _FailsOnce(this.said, {required this.fails});
  final String said;
  final bool fails;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderFailsOnce(said, fails);

  @override
  void updateRenderObject(BuildContext context, _RenderFailsOnce box) => box
    ..said = said
    ..fails = fails
    ..markNeedsSemanticsUpdate();
}

class _RenderFailsOnce extends RenderBox {
  _RenderFailsOnce(this.said, this.fails);
  String said;
  bool fails;

  @override
  Size computeDryLayout(BoxConstraints constraints) =>
      constraints.constrain(const Size(100, 50));

  @override
  void performLayout() => size = computeDryLayout(constraints);

  @override
  void describeSemanticsConfiguration(SemanticsConfiguration config) {
    super.describeSemanticsConfiguration(config);
    config
      ..isSemanticBoundary = true
      ..textDirection = TextDirection.ltr
      ..label = said;
  }

  @override
  void assembleSemanticsNode(
    SemanticsNode node,
    SemanticsConfiguration config,
    Iterable<SemanticsNode> children,
  ) {
    if (fails) {
      fails = false;
      throw TypeError();
    }
    super.assembleSemanticsNode(node, config, children);
  }
}

void main() {
  final binding = SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  for (final (name, behind, words) in [
    ('Server name', 'People', ['Server name', 'Name', 'Save', 'Cancel']),
    (
      'Updates, asking first',
      'Update now',
      ['Update to WordPerch 0.2.0', 'Update', 'Cancel'],
    ),
  ]) {
    testWidgets('$name opens in light mode with a screen reader on', (
      tester,
    ) async {
      final page = phonePages.firstWhere((page) => page.name == name);
      final read = <String, (List<String>, List<String>)>{};
      for (final appearance in ['DARK', 'PAPER']) {
        await PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            for (final word in words) {
              expect(find.bySemanticsLabel(RegExp(word)), findsWidgets);
            }
            final sheet = _readOut(tester);
            Navigator.of(tour.context).pop();
            await tour.settle();
            expect(
              find.bySemanticsLabel(RegExp('^$behind\\b')),
              findsOneWidget,
            );
            read[appearance] = (sheet, _readOut(tester));
          },
          screen: const Size(402, 874),
          appearance: appearance,
          state: page.state,
          replies: page.replies,
        );
      }
      expect(read['PAPER']!.$1, read['DARK']!.$1);
      expect(read['PAPER']!.$2, read['DARK']!.$2);
    });
  }
  testWidgets('a frame Flutter gives up on is still read out', (tester) async {
    Widget page(String said, {required bool fails}) =>
        Center(child: _FailsOnce(said, fails: fails));
    await tester.pumpWidget(page('Before', fails: false));
    final before = binding.semanticsFinishedAgain;
    await tester.pumpWidget(page('After', fails: true));
    expect(binding.semanticsFinishedAgain, before + 1);
    expect(_readOut(tester).join(), contains('After'));
  });

  testWidgets('a title is told to the phone as a heading', (tester) async {
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: Column(
          children: [
            Semantics(header: true, child: const Text('A title')),
            Semantics(
              header: true,
              headingLevel: 4,
              child: const Text('A small title'),
            ),
            Semantics(container: true, child: const Text('Only words')),
          ],
        ),
      ),
    );
    expect(binding.headings, containsPair('A title', 2));
    expect(binding.headings, containsPair('A small title', 4));
    expect(binding.headings, containsPair('Only words', 0));
  });

  test('SteadySemantics is deleted once Flutter needs no help', () {
    expect(
      FlutterVersion.version,
      startsWith('3.50.'),
      reason:
          'If this Flutter has the fix from flutter/flutter#192724, delete '
          '_SteadyOwner. If not, name its version here.',
    );
  });
}
