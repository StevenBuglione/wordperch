import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';

const newChat = bool.fromEnvironment('WORDPERCH_NEW_CHAT', defaultValue: true);

@visibleForTesting
bool? newChatInTests;

bool newChatOn(BuildContext context) {
  var on = newChat;
  assert(() {
    on = newChatInTests ?? on;
    return true;
  }(), 'Reads the switch a test sets');
  if (!on) return false;
  final display = displayOf(context);
  return display.mobile && !display.short;
}
