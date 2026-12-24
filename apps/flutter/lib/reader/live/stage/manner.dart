import 'package:flutter/widgets.dart';

import '../../../ui/stage/look.dart';
import '../../../ui/typography.dart';

class StageManner extends InheritedWidget {
  const StageManner({
    this.opening,
    this.plainVoice = false,
    required super.child,
    super.key,
  });
  final String? opening;
  final bool plainVoice;

  static StageManner? _of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<StageManner>();

  static String? openingOf(BuildContext context) => _of(context)?.opening;

  static TextStyle spoken(BuildContext context, StageLook look, double size) =>
      _of(context)?.plainVoice ?? false
      ? type(
          size * .83,
          weight: FontWeight.w500,
          color: look.ink,
          height: 1.24,
          tracking: size * -.02,
          optical: true,
        )
      : look.spoken(size);

  @override
  bool updateShouldNotify(StageManner old) =>
      old.opening != opening || old.plainVoice != plainVoice;
}
