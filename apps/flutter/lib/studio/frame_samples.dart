import 'dart:convert';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class FrameSamples {
  FrameSamples(this.canvas, {bool afterSheet = false})
    : _targets = afterSheet ? [95, 245, 365, 535] : [55, 130, 255, 395];
  final GlobalKey canvas;
  final _frames = <(int, ui.Image)>[];
  final _watch = Stopwatch();
  bool _live = false;
  bool _done = false;
  final List<int> _targets;

  void begin() {
    if (_live) return;
    _live = true;
    _watch.start();
    WidgetsBinding.instance.addPostFrameCallback(_tick);
  }

  void _tick(Duration stamp) {
    if (_done || _frames.length == _targets.length) return;
    final ms = _watch.elapsedMilliseconds;
    if (ms >= _targets[_frames.length]) {
      final box = canvas.currentContext?.findRenderObject();
      if (box is RenderRepaintBoundary && box.hasSize && box.attached) {
        final image = box.toImageSync(
          pixelRatio: box.size.longestSide > 1300 ? .7 : 1,
        );
        _frames.add((ms, image));
      }
    }
    if (_frames.length < _targets.length) {
      WidgetsBinding.instance.addPostFrameCallback(_tick);
      WidgetsBinding.instance.scheduleFrame();
    }
  }

  Future<List<Map<String, Object>>> finish() async {
    if (!_live) return [];
    while (_frames.length < _targets.length &&
        _watch.elapsedMilliseconds < 950) {
      await WidgetsBinding.instance.endOfFrame;
    }
    _done = true;
    final frames = <Map<String, Object>>[];
    for (final (elapsed, image) in _frames) {
      final data = await image.toByteData(format: ui.ImageByteFormat.png);
      if (data == null) continue;
      frames.add({
        'elapsedMs': elapsed,
        'png': base64Encode(data.buffer.asUint8List()),
      });
    }
    return frames;
  }

  void dispose() {
    _done = true;
    _watch.stop();
    for (final (_, image) in _frames) {
      image.dispose();
    }
    _frames.clear();
  }
}
