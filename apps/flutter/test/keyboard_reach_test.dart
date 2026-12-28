import 'dart:ui' show Size, Tristate;

import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart' show AxisDirection, Scrollable;
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/wide/beside.dart';

import 'support/heard_order.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _screen = Size(1194, 834);

const _elsewhere = {
  'Focus': 'Space starts and stops it: wide_keys_test',
  'Searching the notebook': 'A phone page. Wide windows search in the notebook',
};

final _wide = <String, Future<void> Function(PhoneTour tour)>{
  'Books': (tour) => tour.visit(['library']),
  'A new chat': _chats(const ['New chat']),
  'A chat': _chats(const ['Is the keeper telling the truth']),
  'A book in Chats': _chats(const ['A World of Tides']),
  'A book with no picture in Chats': _chats(const ['A World of Tides']),
  'What it knows': (tour) async {
    await _chats(const ['The River Gate'])(tour);
    await tour.tapStarting('The old map shows a bridge');
  },
  'A book’s recap': _chats(const ['A World of Tides', 'Recap']),
  'Who’s who': _chats(const ['A World of Tides', 'Who’s who']),
  'A quiz': _chats(const ['A World of Tides', 'Quiz']),
  'Connect Kavita': (tour) async {
    await tour.visit(['settings']);
    await tour.steps(['Library & downloads', 'Connect']);
  },
  'Plugin updates': (tour) async {
    await tour.visit(['admin', 'plugins']);
    await tour.steps(['See updates']);
  },
  'A journal': _journal('The River Gate, 7 highlights'),
  'A finished book on one page': _journal('A World of Tides, 2', [
    'This book on one page',
  ]),
  'How your notes are kept': (tour) =>
      _further(tour, 'How your notes are kept'),
};

Future<void> Function(PhoneTour tour) _chats(List<String> then) =>
    (tour) async {
      await tour.visit(['chats']);
      await tour.steps(then);
    };

Future<void> Function(PhoneTour tour) _journal(
  String book, [
  List<String> then = const [],
]) => (tour) async {
  await tour.visit(['notebook']);
  await tour.tapStarting(book);
  await tour.steps(then);
};

Future<void> _further(PhoneTour tour, String line) async {
  await tour.visit(['notebook']);
  final list = find.descendant(
    of: find.byType(ListBeside),
    matching: find.byWidgetPredicate(
      (it) => it is Scrollable && it.axisDirection == AxisDirection.down,
    ),
  );
  await tour.tester.scrollUntilVisible(
    find.textContaining(line),
    120,
    scrollable: list.last,
  );
  await tour.settle();
  await tour.tester.tap(find.textContaining(line));
  await tour.settle();
}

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
    testWidgets('${page.name} can be used with a keyboard and heard in order', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      await PhoneTour.run(
        tester,
        (tour) async {
          await (_wide[page.name] ?? page.open)(tour);
          expect(_outOfReach(tester), isEmpty, reason: page.name);
          if (!inAnotherOrder.containsKey(page.name)) {
            expect(heardOutOfOrder(tester, page.name, panes: true), isNull);
          }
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
