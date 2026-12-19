import 'dart:convert';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';

import '../reader/focus/remote_key.dart';
import '../reader/focus/speed.dart';
import '../reader/focus/stage.dart';
import '../reader/listen_view.dart';
import '../reader/note_list.dart';
import '../reader/notes/detail.dart';
import '../reader/page_body.dart';
import '../reader/tv_page.dart';
import 'catalog.dart';

class Driver {
  Driver(this.canvas, this.display, this.resize);
  final GlobalKey canvas;
  final String Function() display;
  final ValueChanged<String> resize;

  Iterable<Element> _tree() sync* {
    final elements = <Element>[];
    void visit(Element node) {
      if (node.widget case TickerMode(enabled: false)) return;
      if (node.widget case Offstage(offstage: true)) return;
      if (node.widget case Visibility(visible: false)) return;
      elements.add(node);
      node.visitChildElements(visit);
    }

    canvas.currentContext?.visitChildElements(visit);
    yield* elements.reversed;
  }

  Map<String, Element> get controls {
    final found = <String, Element>{};
    for (final e in _tree()) {
      final w = e.widget;
      if (w is Semantics &&
          w.properties.onTap != null &&
          w.properties.label != null) {
        found.putIfAbsent(w.properties.label!, () => e);
      }
      if (w is Text && w.data != null) {
        found.putIfAbsent('text:${w.data}', () => e);
      }
      if (w is RawImage && w.image != null) found['@art'] = e;
      if (w is NoteList) found['@notebook'] = e;
      if (w is NoteDetail) found['@detail'] = e;
      if (w is PageBody) found['@page'] = e;
      if (w is TvPage) found['@remote'] = e;
      if (w is ListenView) found['@listen'] = e;
      if (w is RemoteKey && w.target == PlayerTarget.speed) found['@speed'] = e;
      if (w is FocusSpeed) found['@speed'] = e;
      if (w is FocusStage) {
        found['@focus'] = e;
        found[w.r.playing ? '@playing' : '@paused'] = e;
      }
    }
    return found;
  }

  Future<Element> _wait(String name) async {
    for (int i = 0; i < 42; i++) {
      final all = controls;
      for (final label in name.split('|')) {
        final e = all[label];
        if (e != null) return e;
      }
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    throw StateError('Could not find $name on ${display()}');
  }

  Future<void> _tap(Element element) async {
    await Scrollable.ensureVisible(
      element,
      alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
    );
    await WidgetsBinding.instance.endOfFrame;
    if (!element.mounted) throw StateError('Control moved');
    final render = element.findRenderObject()! as RenderBox;
    final point = render.localToGlobal(render.size.center(Offset.zero));
    final hit = HitTestResult();
    final binding = WidgetsBinding.instance;
    binding.hitTestInView(hit, point, View.of(element).viewId);
    if (!hit.path.any((entry) => entry.target == render)) {
      throw StateError('Control is covered or outside the viewport');
    }
    binding.handlePointerEvent(PointerDownEvent(pointer: 42, position: point));
    await Future<void>.delayed(const Duration(milliseconds: 65));
    binding.handlePointerEvent(PointerUpEvent(pointer: 42, position: point));
  }

  Future<void> step(String name, int index) async {
    final (_, action, expect) = journeys[name]![index];
    final tv = display() == 'tv';
    switch (action) {
      case '@library' when tv:
        await Navigator.maybePop(await _wait('@page'));
        await _wait('@notebook');
        await Future<void>.delayed(const Duration(milliseconds: 430));
        await _tap(await _wait('Library'));
      case '@library':
        if (!controls.containsKey('@notebook')) {
          final route = controls['@detail']!;
          await Navigator.maybePop(route);
          await Future<void>.delayed(const Duration(milliseconds: 440));
        }
        await _tap(await _wait('Library'));
      case '@back':
        final route = controls.values.first;
        if (!await Navigator.maybePop(route)) {
          throw StateError('No previous screen');
        }
      case '@center' when display() == 'tv':
        final node = FocusManager.instance.primaryFocus;
        if (node == null) throw StateError('Remote focus is missing');
        const event = KeyDownEvent(
          physicalKey: PhysicalKeyboardKey.enter,
          logicalKey: LogicalKeyboardKey.enter,
          timeStamp: Duration.zero,
        );
        for (final target in [node, ...node.ancestors]) {
          if (target.onKeyEvent?.call(target, event) ==
              KeyEventResult.handled) {
            break;
          }
        }
      case '@center':
        await _tap(await _wait('@focus|@page'));
      case 'Reading mode' when display() == 'tv':
        await _wait('Focus');
      case '@start':
        await _wait('@art');
      default:
        await _tap(await _wait(action));
    }
    await Future<void>.delayed(const Duration(milliseconds: 520));
    await _wait(switch (expect) {
      'Reading mode' when tv => 'Focus',
      '@detail' when tv => '@page',
      _ => expect,
    });
  }

  Future<String> handle(String command) async {
    final parts = command.split('/');
    switch (parts.first) {
      case 'resize':
        final target = preset(parts.last);
        if (target.couch == preset(display()).couch) resize(target.name);
      case 'step':
        await step(parts[1], int.parse(parts[2]));
      case 'settle':
        await _wait('@art');
        await Future<void>.delayed(const Duration(milliseconds: 420));
      case 'snapshot':
        await WidgetsBinding.instance.endOfFrame;
        final boundary =
            canvas.currentContext!.findRenderObject()! as RenderRepaintBoundary;
        final image = await boundary.toImage(
          pixelRatio: parts.last == 'small' ? 0.48 : 1,
        );
        try {
          final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
          return 'data:image/png;base64,${base64Encode(bytes!.buffer.asUint8List())}';
        } finally {
          image.dispose();
        }
    }
    final c = controls;
    final page = c['@page']?.widget as PageBody?;
    final stage = c['@focus']?.widget as FocusStage?;
    return jsonEncode({
      'display': display(),
      'controls': c.keys.where((k) => !k.startsWith('text:')).toList(),
      'offset': page?.reader.offset ?? stage?.r.offset,
      'speed': stage?.r.look.speedIndex,
      'focus': FocusManager.instance.primaryFocus?.debugLabel,
    });
  }
}
