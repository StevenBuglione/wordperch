import 'dart:typed_data';
import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/spoken_nodes.dart';

class _Heard implements SemanticsUpdateBuilder {
  final owners = <int, int>{};

  @override
  dynamic noSuchMethod(Invocation call) {
    final said = call.namedArguments;
    owners[said[#id] as int] = said[#traversalParent] as int;
  }
}

void main() {
  const button = 4, group = 5, hint = 6, nobody = -1;

  void tell(
    SpokenNodes nodes,
    int id, {
    bool isButton = false,
    int owner = nobody,
  }) => nodes.updateNode(
    id: id,
    flags: SemanticsFlags(isButton: isButton),
    actions: 0,
    maxValueLength: 0,
    currentValueLength: 0,
    textSelectionBase: 0,
    textSelectionExtent: 0,
    platformViewId: 0,
    scrollChildren: 0,
    scrollIndex: 0,
    traversalParent: owner,
    scrollPosition: 0,
    scrollExtentMax: 0,
    scrollExtentMin: 0,
    rect: Rect.zero,
    identifier: '',
    label: '',
    labelAttributes: const [],
    value: '',
    valueAttributes: const [],
    increasedValue: '',
    increasedValueAttributes: const [],
    decreasedValue: '',
    decreasedValueAttributes: const [],
    hint: '',
    hintAttributes: const [],
    tooltip: '',
    transform: Float64List(16),
    hitTestTransform: Float64List(16),
    childrenInTraversalOrder: Int32List(0),
    childrenInHitTestOrder: Int32List(0),
    additionalActions: Int32List(0),
    controlsNodes: null,
    inputType: SemanticsInputType.none,
    locale: null,
    minValue: '',
    maxValue: '',
  );

  test('in a browser a button owns no hint, so it keeps its own name', () {
    final heard = _Heard(), buttons = <int>{};
    final first = SpokenNodes(heard, browserButtons: buttons);
    tell(first, button, isButton: true);
    tell(first, group);

    final later = SpokenNodes(heard, browserButtons: buttons);
    tell(later, hint, owner: button);
    expect(heard.owners[hint], nobody);
    tell(later, hint, owner: group);
    expect(heard.owners[hint], group);

    tell(later, button);
    tell(later, hint, owner: button);
    expect(heard.owners[hint], button);
  });

  test('a phone hears who owns what as Flutter tells it', () {
    final heard = _Heard(), phone = SpokenNodes(heard);
    tell(phone, button, isButton: true);
    tell(phone, hint, owner: button);
    expect(heard.owners[hint], button);
  });
}
