import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../presets.dart';
import 'screen_kind.dart' if (dart.library.js_interop) 'screen_kind_web.dart';

bool televisionOf(BuildContext context) =>
    context.dependOnInheritedWidgetOfExactType<DisplayScope>()?.tv ?? false;

class DisplayScope extends InheritedWidget {
  const DisplayScope(
    this.tv, {
    this.phoneScreen,
    this.tabletScreen,
    this.roomy = false,
    required super.child,
    super.key,
  });
  final bool tv, roomy;
  final bool? phoneScreen, tabletScreen;
  @override
  bool updateShouldNotify(DisplayScope old) =>
      old.tv != tv ||
      old.roomy != roomy ||
      old.phoneScreen != phoneScreen ||
      old.tabletScreen != tabletScreen;
}

Display displayOf(BuildContext context) {
  final size = MediaQuery.sizeOf(context);
  final scope = context.dependOnInheritedWidgetOfExactType<DisplayScope>();
  final tv = scope?.tv ?? false;
  if (!tv &&
      (scope?.roomy ?? false) &&
      size.width >= 600 &&
      size.height > 500) {
    return Display('roomy', 'Window', size.width, size.height);
  }
  if (kIsWeb && !tv) {
    return browserDisplay(
      size,
      phoneScreen: scope?.phoneScreen ?? browserPhone,
      tabletScreen: scope?.tabletScreen ?? browserTablet,
    );
  }
  final tablet =
      scope?.tabletScreen ??
      (defaultTargetPlatform == TargetPlatform.iOS ||
          defaultTargetPlatform == TargetPlatform.android);
  if (!tv && tablet) {
    if (size.width >= 600 && size.width < 800 && size.height > size.width) {
      return Display('pad', 'Window', size.width, size.height);
    }
    final screen = Display('tablet', 'Window', size.width, size.height);
    if (screen.landscapeTablet || size.width >= 1000 && screen.portraitTablet) {
      return screen;
    }
  }
  return Display.fromSize(size.width, size.height, tv: tv);
}

double onPhone(BuildContext context, double phone, double other) =>
    displayOf(context).mobile ? phone : other;

BoxConstraints? readingSheetConstraints(BuildContext context) =>
    displayOf(context).tabletTools ? const BoxConstraints(maxWidth: 680) : null;

Display browserDisplay(
  Size size, {
  required bool phoneScreen,
  bool tabletScreen = false,
}) {
  final width = size.width;
  final phone = width < 600 || (phoneScreen && width < 1100);
  final short = phone && size.height < 540 && width >= 520;
  if (phone) {
    return Display(short ? 'landscape' : 'phone', 'Window', width, size.height);
  }
  if (!tabletScreen) {
    return Display(
      width < 1000 ? 'compact' : 'web',
      'Window',
      width,
      size.height,
    );
  }
  final name = width < 800 && size.height <= width
      ? 'compact'
      : width > size.height || width >= 1000
      ? 'tablet'
      : 'pad';
  return Display(name, 'Window', width, size.height);
}
