import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

const _wayBack = {
  'Back',
  'Back to notes',
  'Cancel',
  'Close',
  'Close book',
  'Close X-Ray',
  'Done',
  'Not now',
};

const _backTo = {
  'Highlights': 'Notes',
  'A book in Chats': 'Chats',
  'A book with no picture in Chats': 'Chats',
};

const inAnotherOrder = {
  'Home while it loads': 'Says only that it is loading',
  'The page': 'The words of the book come first',
  'Listening': 'The words of the book come first',
  'Focus': 'The words of the book come first',
};

const _untitled = {'Chats', 'A new chat'};

const _sameRow = 8.0;

typedef _Heard = ({String words, bool heading, Rect place});

Rect _placeOf(SemanticsNode node) {
  var place = node.rect;
  for (SemanticsNode? at = node; at != null; at = at.parent) {
    if (at.transform case final moved?) {
      place = MatrixUtils.transformRect(moved, place);
    }
  }
  return place;
}

List<_Heard> _heard(WidgetTester tester) => [
  for (final node in tester.semantics.simulatedAccessibilityTraversal())
    if (node.getSemanticsData() case final said)
      (
        words: [
          said.label,
          said.tooltip,
          said.value,
          said.hint,
        ].firstWhere((part) => part.isNotEmpty, orElse: () => ''),
        heading: said.flagsCollection.isHeader,
        place: _placeOf(node),
      ),
];

String? heardOutOfOrder(
  WidgetTester tester,
  String name, {
  bool panes = false,
  bool complete = true,
}) {
  final heard = _heard(tester);
  final all = heard.map((said) => said.words.split('\n').first).join(' | ');
  final back = heard.indexWhere(
    (said) => !panes && _backTo.containsKey(name)
        ? !said.heading && said.words == _backTo[name]
        : _wayBack.contains(said.words),
  );
  final title = heard.indexWhere((said) => said.heading, back + 1);
  if (complete && back < 0 && title < 0 && !_untitled.contains(name)) {
    return '$name has neither a way back nor a title: $all';
  }
  for (final at in [back, title].where((at) => at >= 0)) {
    final top = heard[at];
    final early = heard
        .take(at)
        .where(
          (said) =>
              said.place.top > top.place.bottom - _sameRow &&
              (!panes || said.place.right > top.place.left + _sameRow),
        );
    if (early.isNotEmpty) {
      return '$name says “${early.first.words}” before “${top.words}”: $all';
    }
  }
  return null;
}
