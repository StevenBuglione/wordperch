import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';

bool takeLeftText(
  Offset middle, {
  required String before,
  required String text,
  required bool hidden,
}) {
  final hits = HitTestResult();
  final binding = RendererBinding.instance;
  final view = binding.renderViews.firstOrNull?.flutterView.viewId;
  if (view == null) return false;
  binding.hitTestInView(hits, middle, view);
  final field = hits.path
      .map((hit) => hit.target)
      .whereType<RenderEditable>()
      .firstOrNull;
  if (field == null || field.readOnly || field.obscureText != hidden) {
    return false;
  }
  final owner = field.textSelectionDelegate;
  final held = owner.textEditingValue.text;
  if (held == text) return true;
  if (held != before && before.isNotEmpty) return false;
  void hand() {
    if (!field.attached || owner.textEditingValue.text != held) return;
    owner.userUpdateTextEditingValue(
      TextEditingValue(
        text: text,
        selection: TextSelection.collapsed(offset: text.length),
      ),
      SelectionChangedCause.keyboard,
    );
  }

  final scheduler = SchedulerBinding.instance;
  if (scheduler.schedulerPhase == SchedulerPhase.persistentCallbacks) {
    scheduler.addPostFrameCallback((_) => hand());
  } else {
    hand();
  }
  return true;
}
