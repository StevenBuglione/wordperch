import 'dart:ui';

import 'package:flutter/scheduler.dart';

import '../../data/api.dart';
import '../../data/diagnostics/reports.dart';
import '../../data/reading_settings.dart';

class TurnFrames {
  TurnFrames(Api api) : _reports = DeviceReports.of(api);
  final DeviceReports? _reports;
  bool _waiting = false;

  void moved(PageTurn style) {
    final reports = _reports;
    if (reports == null || _waiting) return;
    _waiting = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _waiting = false;
      reports.turns.note(
        PlatformDispatcher.instance.frameData.frameNumber,
        'page_${style.name}',
      );
    });
  }
}
