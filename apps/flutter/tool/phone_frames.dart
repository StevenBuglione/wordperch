import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/diagnostics/start.dart';
import 'package:wordperch_playground/reader/player_pull.dart';
import 'package:wordperch_playground/studio/catalog.dart';
import 'package:wordperch_playground/studio/driver.dart';
import 'package:wordperch_playground/studio/library.dart';

const _reports = String.fromEnvironment('REPORTS');

Future<void> main() async {
  final storage = DeviceStorage({
    'welcomed': '1',
    'ui.language': 'en',
    if (const bool.fromEnvironment('SOLID')) 'a11y.solid': 'on',
  });
  await storage.isolate(() async {
    final binding = WidgetsFlutterBinding.ensureInitialized();
    final folder = await getApplicationDocumentsDirectory();
    final file = File('${folder.path}/frames.json');
    if (await file.exists()) await file.delete();
    final results = <String, Object>{};
    final reports = _reports.isEmpty ? null : watchThisDevice();
    final frames = <ui.FrameTiming>[];
    final style = DeviceStyle(await ReadingSettings.open(null));
    final collect = frames.addAll;
    binding.addTimingsCallback(collect);
    var recording = true;
    final intervals = <String, List<(int, int)>>{};
    final ticks = <(int, bool)>[];
    int clock() => binding.currentSystemFrameTimeStamp.inMicroseconds;
    void observe(Duration _) {
      if (!recording) return;
      ticks.add((clock(), binding.hasScheduledFrame));
      binding.addPostFrameCallback(observe);
    }

    binding.addPostFrameCallback(observe);
    try {
      for (final scene in ['home', 'details', 'library']) {
        final key = GlobalKey();
        final library = StudioLibrary('standard');
        if (const bool.fromEnvironment('PREPARE_BYTES')) {
          for (var i = 0; i < library.books.length; i++) {
            await library.covers.get(i);
          }
        }
        runApp(
          ReaderApplication(
            library.open(tv: false, watch: reports),
            key: key,
            style: style,
            startPath: scenes[scene]!.$3,
            navigate: (_) {},
          ),
        );
        await Future<void>.delayed(const Duration(milliseconds: 1800));
        reports?.developing(on: _reports == 'development');
        if (scene == 'home') {
          final driver = Driver(key, () => 'phone', (_) {});
          for (final (name, action, expected) in [
            ('open', 'Details|About the book', 'Chapters'),
            ('return', '@back', 'Continue reading'),
            ('tabs', 'Library', 'The River Gate'),
            ('tabs', 'Home', 'Continue reading'),
            ('open', 'Details|About the book', 'Chapters'),
            ('return', '@back', 'Continue reading'),
          ]) {
            final from = clock();
            await driver.perform(action, expected);
            intervals.putIfAbsent(name, () => []).add((from, clock()));
          }
        }
        final scroll = _scroll(key);
        final target = scroll.maxScrollExtent.clamp(0.0, 950.0);
        if (target < 50) throw StateError('short scroll on $scene');
        final sample = intervals[scene] = <(int, int)>[];
        for (final stop in [target, 0.0, target, 0.0]) {
          await binding.endOfFrame;
          final from = clock();
          await scroll.animateTo(
            stop,
            duration: const Duration(milliseconds: 900),
            curve: Curves.linear,
          );
          sample.add((from, clock()));
          await Future<void>.delayed(const Duration(milliseconds: 120));
        }
        if (scene == 'home') {
          final driver = Driver(key, () => 'phone', (_) {});
          await driver.perform('Listen', '@listen');
          final control = driver.controls['Minimize']!;
          final route = ModalRoute.of(control)! as ReaderRoute<Object?>;
          final pull = control.findAncestorWidgetOfExactType<PlayerPull>()!;
          route.beginPull();
          await binding.endOfFrame;
          final from = clock();
          for (var i = 1; i <= 48; i++) {
            route.pull(i / 96);
            await binding.endOfFrame;
          }
          route.release(true, pull.minimize, phone: true);
          await route.completed;
          await binding.endOfFrame;
          if (!driver.controls.containsKey('@mini')) {
            throw StateError('No dock');
          }
          intervals['pull'] = [(from, clock())];
        }
      }
      await Future<void>.delayed(const Duration(milliseconds: 1400));
      for (final MapEntry(key: scene, value: sample) in intervals.entries) {
        final vsync = <int>[],
            build = <int>[],
            raster = <int>[],
            total = <int>[];
        for (final (from, to) in sample) {
          for (var i = 1; i < ticks.length; i++) {
            final (previous, scheduled) = ticks[i - 1];
            final at = ticks[i].$1;
            if ((scheduled || scene == 'pull') &&
                at > previous &&
                previous > from &&
                at <= to) {
              vsync.add(at - previous);
            }
          }
          for (final frame in frames) {
            final at = frame.timestampInMicroseconds(ui.FramePhase.vsyncStart);
            if (at <= from || at > to) continue;
            total.add(frame.totalSpan.inMicroseconds);
            build.add(frame.buildDuration.inMicroseconds);
            raster.add(frame.rasterDuration.inMicroseconds);
          }
        }
        if (vsync.isEmpty || total.isEmpty) {
          throw StateError('No frame data for $scene');
        }
        results[scene] = {
          'totalUs': total,
          'hz': binding.platformDispatcher.views.first.display.refreshRate,
          'vsyncUs': vsync,
          'buildUs': build,
          'rasterUs': raster,
        };
      }
    } on Object catch (error) {
      results['failure'] = error.toString();
    } finally {
      recording = false;
      binding.removeTimingsCallback(collect);
    }
    await file.writeAsString(jsonEncode(results), flush: true);
  });
}

ScrollPosition _scroll(GlobalKey key) {
  final driver = Driver(key, () => 'phone', (_) {});
  final positions = <ScrollPosition>{};
  for (final e in driver.controls.values) {
    final pos = Scrollable.maybeOf(e, axis: Axis.vertical)?.position;
    if (pos != null && pos.hasContentDimensions) positions.add(pos);
  }
  return positions.reduce(
    (a, b) => a.viewportDimension > b.viewportDimension ? a : b,
  );
}
