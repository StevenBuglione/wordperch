import 'package:flutter/widgets.dart';

import 'adaptive.dart';
import 'tones.dart';

Color hintInk(BuildContext context) {
  final tones = Tones.of(context);
  return displayOf(context).mobile ? tones.phoneHint : tones.secondary;
}
