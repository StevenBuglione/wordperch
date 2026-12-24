import 'dart:async';

import '../../data/diagnostics/reports.dart';
import '../../data/diagnostics/store_host.dart'
    if (dart.library.js_interop) '../../data/diagnostics/store_web.dart'
    as kept;
import '../../data/diagnostics/system_host.dart'
    if (dart.library.js_interop) '../../data/diagnostics/system_web.dart'
    as host;
import '../../data/release.dart';
import '../../domain/device_report.dart';
import 'hooks.dart';

DeviceReports watchThisDevice({bool Function() tv = _phone}) {
  late final ReportHooks hooks;
  final reports = DeviceReports(
    store: kept.PlatformReports(),
    system: host.PlatformSystem(tv: tv),
    version: appBuild == 0 ? appVersion : '$appVersion-$appBuild',
    idle: () => hooks.idle(),
    queue: ReportQueue(mostBytes: kept.mostKept),
  );
  hooks = ReportHooks(reports)..attach();
  reports.system.watch(() => unawaited(reports.findLastRun()));
  unawaited(reports.findLastRun());
  return reports;
}

bool _phone() => false;
