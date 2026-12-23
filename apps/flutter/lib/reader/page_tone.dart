import 'package:material_ui/material_ui.dart';

import '../kit.dart';

Tones pageControlsTone(BuildContext context, Color paper) {
  if (ThemeData.estimateBrightnessForColor(paper) == Brightness.light) {
    return Tones.paper;
  }
  return Tones.of(context) == Tones.contrast ||
          MediaQuery.highContrastOf(context)
      ? Tones.contrast
      : Tones.phoneDark;
}
