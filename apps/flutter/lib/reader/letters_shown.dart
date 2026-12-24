import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';

import '../data/late_letters.dart';
import '../ui/typography.dart';

bool showsLateLetters() {
  var found = false;
  bool plain(InlineSpan span) {
    final style = span.style;
    found =
        style?.fontStyle == FontStyle.italic || style?.fontFamily == codeFamily;
    return !found;
  }

  void look(RenderObject object) {
    if (found) return;
    if (object is RenderParagraph) object.text.visitChildren(plain);
    if (!found) object.visitChildrenForSemantics(look);
  }

  for (final view in RendererBinding.instance.renderViews) {
    look(view);
  }
  return found;
}

Future<void> bringLateLetters(Future<void> Function() opened) async {
  final scheduler = SchedulerBinding.instance;
  final letters = LateLetters.here = LateLetters(
    moving: () => scheduler.transientCallbackCount > 0,
    showing: showsLateLetters,
  );
  await scheduler.endOfFrame;
  await opened();
  await Future.any([
    scheduler.scheduleTask(() {}, Priority.idle),
    Future<void>.delayed(const Duration(seconds: 5)),
  ]);
  await letters.bring();
}
