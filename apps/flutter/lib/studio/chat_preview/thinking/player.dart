import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../answers.dart';
import '../server.dart';
import 'trace.dart';

class TracePlayer extends ChangeNotifier implements PreviewAnswer {
  TracePlayer(this.script);
  final TraceScript script;
  final _written = Completer<ScriptedAnswer>();
  static const pace = 118;
  int now = -1;
  int? _stopped;
  bool frozen = false;

  @override
  Future<ScriptedAnswer> get written => _written.future;
  bool get started => now >= 0;
  int get _ends =>
      script.answers + (script.body.length / pace * 1000).ceil() + 250;

  Trace get trace {
    final seen = script.at(math.max(0, now), stopped: _stopped);
    return Trace(
      blocks: seen.blocks,
      line: seen.line,
      state: _written.isCompleted && seen.state == TraceState.answering
          ? TraceState.done
          : seen.state,
      seconds: seen.seconds,
      summary: seen.summary,
    );
  }

  String get body {
    if (now < script.answers) return '';
    final end = _stopped ?? now;
    final many = math.max(0, end - script.answers) * pace ~/ 1000;
    final whole = script.body;
    if (many >= whole.length) return whole;
    return whole.substring(
      0,
      math.max(0, whole.lastIndexOf(RegExp(r'\s'), many)),
    );
  }

  void advance(double seconds) {
    if (!started || frozen || _written.isCompleted) return;
    now += (seconds * 1000).round();
    _settle();
  }

  void jump(int to, {bool freeze = true}) {
    now = to;
    frozen = freeze;
    _settle();
  }

  void _settle() {
    if (script.stops case final cut? when now >= cut) return stop();
    if (now >= _ends) _finish();
    notifyListeners();
  }

  @override
  void stop() {
    if (_written.isCompleted) return;
    _stopped = math.min(now, script.stops ?? now);
    _finish();
    notifyListeners();
  }

  void _finish() {
    if (_written.isCompleted) return;
    final whole = _stopped == null;
    _written.complete((
      steps: const <String>[],
      body: body,
      cited: whole ? script.cited : null,
      next: whole ? script.next : const <String>[],
    ));
  }
}
