import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

Future<void> speakOnReturn(BuildContext trigger) async {
  final above = ModalRoute.of(trigger)?.secondaryAnimation;
  if (above != null && !above.isDismissed) {
    final gone = Completer<void>();
    void turned(AnimationStatus status) {
      if (status.isDismissed && !gone.isCompleted) gone.complete();
    }

    above.addStatusListener(turned);
    await gone.future;
    above.removeStatusListener(turned);
  }
  await WidgetsBinding.instance.endOfFrame;
  if (!trigger.mounted || ModalRoute.isCurrentOf(trigger) != true) return;
  _button(trigger as Element)?.sendSemanticsEvent(const FocusSemanticEvent());
}

RenderObject? _button(Element trigger) {
  RenderObject? found;
  void look(Element element) {
    if (found != null) return;
    if (element case RenderObjectElement(
      renderObject: final RenderSemanticsAnnotations spoken,
    ) when spoken.properties.button ?? false) {
      found = spoken;
    } else {
      element.visitChildren(look);
    }
  }

  look(trigger);
  return found;
}
