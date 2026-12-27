import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:wordperch_playground/native_main.dart' as app;

const _desk = String.fromEnvironment('DESK');

List<SemanticsNode> _readable() {
  final found = <SemanticsNode>[];
  bool visit(SemanticsNode node) {
    if (!node.isInvisible && !node.isMergedIntoParent) found.add(node);
    node.visitChildren(visit);
    return true;
  }

  for (final view in RendererBinding.instance.renderViews) {
    final root = view.owner?.semanticsOwner?.rootSemanticsNode;
    if (root != null) visit(root);
  }
  return found;
}

String _words(SemanticsNode node) {
  final data = node.getSemanticsData();
  return [
    data.label,
    data.value,
    data.hint,
  ].where((said) => said.isNotEmpty).join(', ');
}

bool _does(SemanticsNode node, SemanticsAction action, [Object? words]) {
  if (!node.getSemanticsData().hasAction(action)) return false;
  node.owner!.performAction(node.id, action, words);
  return true;
}

Object? _answer(Map<String, Object?> asked) {
  final wanted = asked['on'];
  final nodes = _readable();
  if (wanted is! String) {
    return [
      for (final node in nodes)
        if (_words(node) case final said when said.isNotEmpty) said,
    ];
  }
  final shape = RegExp('^(?:$wanted)\$', dotAll: true);
  final node = nodes.where((n) => shape.hasMatch(_words(n))).firstOrNull;
  if (node == null) return false;
  if (asked['type'] case final String words) {
    _does(node, SemanticsAction.focus);
    _does(node, SemanticsAction.tap);
    return _does(node, SemanticsAction.setText, words);
  }
  return _does(node, SemanticsAction.tap);
}

Object? _safely(Map<String, Object?> asked) {
  try {
    return _answer(asked);
  } on Object catch (error, at) {
    return {'failed': '$error', 'at': '$at'};
  }
}

Future<void> _serve() async {
  final asking = File('$_desk/asked.json'), told = File('$_desk/told.json');
  var last = 0;
  while (true) {
    await Future<void>.delayed(const Duration(milliseconds: 100));
    try {
      final asked =
          jsonDecode(await asking.readAsString()) as Map<String, Object?>;
      final number = asked['number']! as int;
      if (number == last) continue;
      last = number;
      final part = File('${told.path}.part');
      await part.writeAsString(
        jsonEncode({
          'number': number,
          'state': WidgetsBinding.instance.lifecycleState?.name,
          'answer': _safely(asked),
        }),
      );
      await part.rename(told.path);
    } on FileSystemException {
      continue;
    } on FormatException {
      continue;
    }
  }
}

void main() {
  app.main();
  WidgetsBinding.instance.ensureSemantics();
  unawaited(_serve());
}
