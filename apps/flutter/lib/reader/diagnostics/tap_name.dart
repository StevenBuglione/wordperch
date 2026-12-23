import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/press.dart';

typedef Tapped = ({String? target, String? label});

final _plain = RegExp(r'^[A-Za-z0-9_]{2,80}$');

Tapped? tappedAt(PointerEvent event) {
  final root = WidgetsBinding.instance.rootElement;
  if (root == null) return null;
  final found = HitTestResult();
  WidgetsBinding.instance.hitTestInView(found, event.position, event.viewId);
  final hit = {
    for (final entry in found.path)
      if (entry.target case final RenderObject object) object,
  };
  String? target, label, owner;
  var element = root;
  while (true) {
    Element? touched, only;
    var children = 0;
    element.visitChildren((child) {
      children++;
      only = child;
      if (hit.contains(child.renderObject)) touched = child;
    });
    final next = touched ?? (children == 1 ? only : null);
    if (next == null) break;
    element = next;
    switch (element.widget) {
      case TextField() || EditableText():
        return (target: owner, label: null);
      case Press(:final name):
        (target, label) = (owner, name);
      case Tooltip(:final message):
        (target, label) = (owner, message);
      case GestureDetector(onTap: != null) || InkResponse(onTap: != null):
        if (label == null) target = owner;
      case StatelessWidget() || StatefulWidget():
        final name = '${element.widget.runtimeType}';
        if (_plain.hasMatch(name)) owner = name;
      default:
    }
  }
  if (target == null && label == null) return null;
  final words = label?.trim() ?? '';
  return (target: target, label: words.length < 2 ? null : words);
}
