import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';

const newChat = bool.fromEnvironment(
  'WORDPERCH_NEW_CHAT',
  defaultValue: true,
);

bool newChatOn(BuildContext context) {
  if (!newChat) return false;
  final display = displayOf(context);
  return display.mobile && !display.short;
}
