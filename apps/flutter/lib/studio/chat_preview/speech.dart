import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../speech/speech_input.dart';

class PreviewSpeech implements SpeechInput {
  static const _line =
      'Why did Jory look surprised when Mara asked about the other map';
  static int _turn = 0;
  static const _more = 'and does the bell mean the bridge is still there';
  Timer? _clock;
  final _watch = Stopwatch();
  @override
  final ValueNotifier<double> level = ValueNotifier(0);
  @override
  final ValueNotifier<String> words = ValueNotifier('');

  @override
  Future<bool> available() async => true;

  @override
  Future<bool> start(VoidCallback ended) async {
    _clock?.cancel();
    words.value = '';
    final spoken = (_turn++).isEven ? _line : _more;
    final all = spoken.split(' ');
    _watch
      ..reset()
      ..start();
    _clock = Timer.periodic(const Duration(milliseconds: 33), (_) {
      final at = _watch.elapsedMilliseconds / 1000;
      final heard = ((at - .6) / .31).floor().clamp(0, all.length);
      final speaking = at > .4 && heard < all.length;
      final beat =
          (math.sin(at * 11) * .5 + .5) * (math.sin(at * 3.7) * .3 + .7);
      level.value = speaking ? .22 + beat * .72 : .05;
      final next = all.take(heard).join(' ');
      if (next != words.value) words.value = next;
    });
    return true;
  }

  @override
  Future<String> finish() async {
    final heard = words.value;
    cancel();
    return heard;
  }

  @override
  void cancel() {
    _clock?.cancel();
    level.value = 0;
  }

  @override
  void dispose() {
    _clock?.cancel();
    level.dispose();
    words.dispose();
  }
}
