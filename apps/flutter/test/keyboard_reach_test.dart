import 'dart:ui' show Size, Tristate;

import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _screen = Size(1194, 834);

const _elsewhere = {
  'Focus': 'Space starts and stops it: wide_keys_test',
  'Searching the notebook': 'A phone page. Wide windows search in the notebook',
};

List<String> _outOfReach(WidgetTester tester) {
  final missed = <String>[];
  void visit(SemanticsNode node, {required bool inLine}) {
    if (node.isInvisible ||
        node.isMergedIntoParent ||
        node.flagsCollection.isHidden) {
      return;
    }
    final data = node.getSemanticsData();
    final reached = data.flagsCollection.isFocused != Tristate.none;
    final closesSheet = data.hasAction(SemanticsAction.dismiss);
    final partOfLine = inLine && !data.flagsCollection.isButton;
    if (data.hasAction(SemanticsAction.tap) &&
        !reached &&
        !closesSheet &&
        !partOfLine) {
      missed.add(data.label.isEmpty ? data.tooltip : data.label);
    }
    node.visitChildren((child) {
      visit(child, inLine: inLine || reached);
      return true;
    });
  }

  for (final view in tester.binding.renderViews) {
    visit(view.owner!.semanticsOwner!.rootSemanticsNode!, inLine: false);
  }
  return missed;
}

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);
  for (final page in phonePages.where(
    (page) => !_elsewhere.containsKey(page.name),
  )) {
    testWidgets('${page.name} can be used with a keyboard', (tester) async {
      final handle = tester.ensureSemantics();
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          expect(_outOfReach(tester), isEmpty, reason: page.name);
        },
        screen: _screen,
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
      );
      handle.dispose();
    });
  }
}
