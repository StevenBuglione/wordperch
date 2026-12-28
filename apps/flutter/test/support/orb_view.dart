import 'dart:ui';

import 'package:flutter/widgets.dart' show View, Widget;
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/orb_light.dart';

class OrbView implements FlutterView {
  OrbView(this._shown);
  final FlutterView _shown;
  bool _orb = false;
  int drawn = 0, skipped = 0;

  void leaveOrbToPictures() => OrbLight.leftToPictures = () => _orb = true;

  @override
  bool operator ==(Object other) =>
      (other is OrbView ? other._shown : other) == _shown;

  @override
  int get hashCode => _shown.hashCode;

  @override
  void render(Scene scene, {Size? size}) {
    if (_orb) {
      skipped++;
    } else {
      drawn++;
      _shown.render(scene, size: size);
    }
    _orb = false;
  }

  @override
  void updateSemantics(SemanticsUpdate update) =>
      _shown.updateSemantics(update);

  @override
  int get viewId => _shown.viewId;

  @override
  PlatformDispatcher get platformDispatcher => _shown.platformDispatcher;

  @override
  Display get display => _shown.display;

  @override
  double get devicePixelRatio => _shown.devicePixelRatio;

  @override
  ViewConstraints get physicalConstraints => _shown.physicalConstraints;

  @override
  Size get physicalSize => _shown.physicalSize;

  @override
  ViewPadding get viewInsets => _shown.viewInsets;

  @override
  ViewPadding get viewPadding => _shown.viewPadding;

  @override
  ViewPadding get systemGestureInsets => _shown.systemGestureInsets;

  @override
  ViewPadding get padding => _shown.padding;

  @override
  GestureSettings get gestureSettings => _shown.gestureSettings;

  @override
  List<DisplayFeature> get displayFeatures => _shown.displayFeatures;

  @override
  DisplayCornerRadii? get displayCornerRadii => _shown.displayCornerRadii;
}

Future<void> pumpOrbView(WidgetTester tester, OrbView view, Widget widget) =>
    tester.pumpWidget(View(view: view, child: widget), wrapWithView: false);
