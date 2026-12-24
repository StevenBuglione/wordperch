import 'dart:convert';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../ui/backdrop_strip.dart';
import '../../ui/glass_layer.dart';
import 'page.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final ask = Uri.base.queryParameters;
  final route = GlassRoute.values.byName(ask['route'] ?? 'capture');
  final speed = double.parse(ask['speed'] ?? '0');
  if (ask['cache'] case final limit?) {
    await SystemChannels.skia.invokeMethod<void>(
      'Skia.setResourceCacheMaxBytes',
      int.parse(limit) * 1024 * 1024,
    );
  }
  final covers = await paintCovers(24);
  if (route != GlassRoute.capture) StripLayer.used = false;
  if (ask['strips'] == '1') StripLayer.used = true;
  GlassBend.prepare();
  while (StripLayer.used && GlassBend.ready.value == null) {
    await Future<void>.delayed(const Duration(milliseconds: 20));
  }
  runApp(
    Directionality(
      textDirection: TextDirection.ltr,
      child: Builder(
        builder: (context) => MediaQuery.fromView(
          view: View.of(context),
          child: WebGlassPage(
            covers: covers,
            route: route,
            parts: ask['parts'] ?? '',
            fade: ask['fade'] == '1',
            pale: ask['tone'] == 'day',
            menu: ask['menu'] == '1',
            start: double.parse(ask['at'] ?? '300'),
            speed: speed,
            nudges: int.parse(ask['nudges'] ?? '0'),
            network: ask['jpeg'] == '1',
            pulse: ask['pulse'] == '1',
          ),
        ),
      ),
    ),
  );
  if (speed <= 0 && ask['pulse'] != '1') return;
  final build = <double>[], raster = <double>[], ends = <int>[];
  SchedulerBinding.instance.addTimingsCallback((timings) {
    for (final time in timings) {
      build.add(time.buildDuration.inMicroseconds / 1000);
      raster.add(time.rasterDuration.inMicroseconds / 1000);
      ends.add(time.timestampInMicroseconds(ui.FramePhase.rasterFinish));
    }
  });
  final warm = int.parse(ask['warm'] ?? '2');
  final long = int.parse(ask['long'] ?? '6');
  await Future<void>.delayed(Duration(seconds: warm));
  debugPrint('LABSTART');
  build.clear();
  raster.clear();
  ends.clear();
  StripLayer.taken = 0;
  StripLayer.pixels = 0;
  final watch = Stopwatch()..start();
  await Future<void>.delayed(Duration(seconds: long));
  final seconds = watch.elapsedMicroseconds / 1e6;
  final gaps = [
    for (var i = 1; i < ends.length; i++) (ends[i] - ends[i - 1]) / 1000,
  ];
  double at(List<double> values, double share) {
    if (values.isEmpty) return -1;
    final sorted = [...values]..sort();
    return sorted[((sorted.length - 1) * share).round()];
  }

  final frames = build.length;
  debugPrint(
    'LAB ${jsonEncode({'route': route.name, 'wasm': kIsWasm, 'frames': frames, 'fps': frames / seconds, 'build50': at(build, .5), 'build95': at(build, .95), 'raster50': at(raster, .5), 'raster95': at(raster, .95), 'gap50': at(gaps, .5), 'gap95': at(gaps, .95), 'gap99': at(gaps, .99), 'capturesPerFrame': frames == 0 ? 0 : StripLayer.taken / frames, 'captureMsPerFrame': 0, 'megapixelsPerFrame': frames == 0 ? 0 : StripLayer.pixels / 1e6 / frames})}',
  );
}
