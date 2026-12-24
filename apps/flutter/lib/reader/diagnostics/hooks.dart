import 'dart:async';
import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart' show DeviceActionKind;
import '../../data/diagnostics/reports.dart';
import 'tap_name.dart';

class ReportHooks with WidgetsBindingObserver {
  ReportHooks(this.reports);
  static const _still = Duration(seconds: 2), _ambient = Duration(seconds: 8);
  final DeviceReports reports;
  final _since = Stopwatch()..start();
  Duration _touched = Duration.zero;
  FlutterExceptionHandler? _presented;
  ErrorCallback? _unhandled;

  bool idle() {
    final rested = _since.elapsed - _touched;
    if (rested < _still) return false;
    return rested > _ambient ||
        WidgetsBinding.instance.transientCallbackCount == 0;
  }

  void attach() {
    final binding = WidgetsBinding.instance;
    _presented = FlutterError.onError;
    FlutterError.onError = (details) {
      if (!details.silent) reports.failed(details.exception, details.stack);
      _presented?.call(details);
    };
    _unhandled = PlatformDispatcher.instance.onError;
    PlatformDispatcher.instance.onError = (error, stack) {
      reports.failed(error, stack);
      return _unhandled?.call(error, stack) ?? false;
    };
    binding
      ..addObserver(this)
      ..addTimingsCallback(_frames);
    GestureBinding.instance.pointerRouter.addGlobalRoute(_pointer);
    HardwareKeyboard.instance.addHandler(_key);
    _pace();
  }

  void detach() {
    FlutterError.onError = _presented;
    PlatformDispatcher.instance.onError = _unhandled;
    WidgetsBinding.instance
      ..removeObserver(this)
      ..removeTimingsCallback(_frames);
    GestureBinding.instance.pointerRouter.removeGlobalRoute(_pointer);
    HardwareKeyboard.instance.removeHandler(_key);
  }

  void _pace() {
    final rate = PlatformDispatcher.instance.views.firstOrNull?.display;
    final hertz = rate?.refreshRate ?? 0;
    if (hertz < 1) return;
    reports.frameBudget = Duration(microseconds: (1000000 / hertz).round());
  }

  void _frames(List<FrameTiming> frames) {
    for (final frame in frames) {
      reports.framed(
        build: frame.buildDuration,
        raster: frame.rasterDuration,
        total: frame.totalSpan,
        frame: frame.frameNumber,
      );
    }
  }

  void _pointer(PointerEvent event) {
    if (event is PointerHoverEvent) return;
    _touched = _since.elapsed;
    if (event is! PointerUpEvent) return;
    reports.tapped();
    if (!reports.development.value) return;
    final tapped = tappedAt(event);
    if (tapped == null) return;
    reports.did(
      DeviceActionKind.tapped,
      target: tapped.target,
      text: tapped.label,
    );
  }

  bool _key(KeyEvent event) {
    _touched = _since.elapsed;
    if (event is KeyDownEvent &&
        (event.logicalKey == LogicalKeyboardKey.enter ||
            event.logicalKey == LogicalKeyboardKey.select)) {
      reports.tapped();
    }
    return false;
  }

  @override
  void didChangeMetrics() => _pace();

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      reports.resumed();
    } else if (state == AppLifecycleState.hidden) {
      unawaited(reports.leaving());
    }
  }
}
