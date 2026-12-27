import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../presets.dart';
import 'screen_kind.dart' if (dart.library.js_interop) 'screen_kind_web.dart';

bool televisionOf(BuildContext context) =>
    context.dependOnInheritedWidgetOfExactType<DisplayScope>()?.tv ?? false;

bool heldScreen() => kIsWeb
    ? browserTablet
    : defaultTargetPlatform == TargetPlatform.iOS ||
          defaultTargetPlatform == TargetPlatform.android;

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

class BetweenSides extends StatelessWidget {
  const BetweenSides(this.taken, {required this.child, super.key});
  final double taken;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final around = MediaQuery.of(context);
    final width = around.size.width - taken;
    return MediaQuery(
      data: around.copyWith(size: Size(width, around.size.height)),
      child: child,
    );
  }
}

Display displayOf(BuildContext context) {
  final scope = context.dependOnInheritedWidgetOfExactType<DisplayScope>();
  return windowDisplay(
    MediaQuery.sizeOf(context),
    tv: scope?.tv ?? false,
    phoneScreen: scope?.phoneScreen ?? browserPhone,
  );
}

Display windowDisplay(
  Size size, {
  bool tv = false,
  bool phoneScreen = false,
  bool browser = kIsWeb,
}) {
  final width = size.width, height = size.height;
  if (tv) return Display.fromSize(width, height, tv: true);
  if (width >= 600 && height >= 500 && !(phoneScreen && width < 1100)) {
    return Display('roomy', 'Window', width, height);
  }
  final short = browser
      ? width >= 520 && height < 540
      : width > height && height < 500;
  return Display(short ? 'landscape' : 'phone', 'Window', width, height);
}

double onPhone(BuildContext context, double phone, double other) =>
    displayOf(context).mobile ? phone : other;

BoxConstraints? readingSheetConstraints(BuildContext context) =>
    displayOf(context).tabletTools ? const BoxConstraints(maxWidth: 680) : null;
