import 'package:flutter/widgets.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

Widget presetWindow(Display display, Widget child, {bool? tv}) => DisplayScope(
  tv ?? display.couch,
  phoneScreen: display.mobile,
  tabletScreen: display.tabletTools,
  child: child,
);
