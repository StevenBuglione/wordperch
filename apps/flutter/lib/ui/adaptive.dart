import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import '../presets.dart';
import 'screen_kind.dart' if (dart.library.js_interop) 'screen_kind_web.dart';

bool televisionOf(BuildContext context) =>
    context.dependOnInheritedWidgetOfExactType<DisplayScope>()?.tv ?? false;

class DisplayScope extends InheritedWidget {
  const DisplayScope(
    this.tv, {
    this.phoneScreen,
    required super.child,
    super.key,
  });
  final bool tv;
  final bool? phoneScreen;
  @override
  bool updateShouldNotify(DisplayScope old) =>
      old.tv != tv || old.phoneScreen != phoneScreen;
}

Display displayOf(BuildContext context) {
  final size = MediaQuery.sizeOf(context);
  final scope = context.dependOnInheritedWidgetOfExactType<DisplayScope>();
  final tv = scope?.tv ?? false;
  if (kIsWeb && !tv) {
    return browserDisplay(
      size,
      phoneScreen: scope?.phoneScreen ?? browserPhone,
    );
  }
  return Display.fromSize(size.width, size.height, tv: tv);
}

BoxConstraints? readingSheetConstraints(BuildContext context) =>
    displayOf(context).portraitTablet
    ? const BoxConstraints(maxWidth: 680)
    : null;

Display browserDisplay(Size size, {required bool phoneScreen}) {
  final width = size.width;
  final phone = width < 600 || (phoneScreen && width < 1100);
  final short = phone && size.height < 540 && width >= 520;
  final name = short
      ? 'landscape'
      : phone
      ? 'phone'
      : width < 800
      ? 'compact'
      : width < 1100
      ? 'pad'
      : 'web';
  return Display(name, 'Window', width, size.height);
}
