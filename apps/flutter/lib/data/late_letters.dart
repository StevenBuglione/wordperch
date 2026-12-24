import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

typedef LateFace = ({String family, String asset});

const lateFaces = <LateFace>[
  (family: 'Newsreader', asset: 'assets/newsreader-italic.ttf'),
  (family: 'Inter', asset: 'assets/inter-italic.ttf'),
  (family: 'JetBrains Mono', asset: 'assets/jetbrains-mono.ttf'),
];

Future<void> _addFace(String family, ByteData bytes) =>
    (FontLoader(family)..addFont(Future.value(bytes))).load();

class LateLetters extends ChangeNotifier {
  LateLetters({
    required this.moving,
    required this.showing,
    AssetBundle? bundle,
    this.add = _addFace,
    this.pause = const Duration(seconds: 1),
  }) : bundle = bundle ?? rootBundle;

  static LateLetters? here;
  static int joined = 0;

  final AssetBundle bundle;
  final bool Function() moving, showing;
  final Future<void> Function(String family, ByteData bytes) add;
  final Duration pause;
  final _bytes = <LateFace, Future<ByteData>>{};
  final _added = <LateFace, Future<void>>{};
  final _done = <LateFace>{};
  Future<List<LateFace>>? _missing;
  List<LateFace>? _absent;
  int _kept = 0;

  Future<List<LateFace>> get missing => _missing ??= _findMissing();

  Future<List<LateFace>> _findMissing() async {
    try {
      final families =
          jsonDecode(await bundle.loadString('FontManifest.json')) as List;
      final known = {
        for (final family in families)
          for (final font in (family as Map)['fonts'] as List)
            (font as Map)['asset'],
      };
      final absent = [
        for (final face in lateFaces)
          if (!known.contains(face.asset)) face,
      ];
      _absent = absent;
      if (absent.length < lateFaces.length) notifyListeners();
      return absent;
    } on Object {
      _missing = null;
      rethrow;
    }
  }

  Future<ByteData> _fetch(LateFace face) => _bytes[face] ??= _download(face);

  Future<ByteData> _download(LateFace face) async {
    try {
      return await bundle.load(face.asset);
    } on Object {
      unawaited(_bytes.remove(face));
      rethrow;
    }
  }

  Future<void> _join(LateFace face) => _added[face] ??= _addTo(face);

  Future<void> _addTo(LateFace face) async {
    try {
      await add(face.family, await _fetch(face));
    } on Object {
      unawaited(_added.remove(face));
      rethrow;
    }
    unawaited(_bytes.remove(face));
    _done.add(face);
    joined++;
    notifyListeners();
  }

  Future<void> bring() async {
    var rest = pause;
    while (true) {
      try {
        final faces = await missing;
        for (final face in faces) {
          if (!_done.contains(face)) await _fetch(face);
        }
        if (faces.every(_done.contains)) return;
        if (_kept == 0 && !moving() && !showing()) {
          for (final face in faces) {
            await _join(face);
          }
          return;
        }
      } on Object {
        rest = pause * 10;
      }
      await Future<void>.delayed(rest);
      if (rest < pause * 10) rest *= 2;
    }
  }

  bool has(String family) =>
      _absent?.every((f) => f.family != family || _done.contains(f)) ?? false;

  Future<bool> before(
    String family, {
    Duration within = const Duration(milliseconds: 500),
  }) async {
    if (within <= Duration.zero) return has(family);
    final over = Stopwatch()..start();
    try {
      final faces = await missing.timeout(within);
      final face = faces.where((face) => face.family == family).firstOrNull;
      if (face == null || _done.contains(face)) return true;
      final left = within - over.elapsed;
      await _fetch(face).timeout(left.isNegative ? Duration.zero : left);
      while (moving()) {
        if (over.elapsed >= within) return false;
        await Future<void>.delayed(const Duration(milliseconds: 30));
      }
      await _join(face);
      return true;
    } on Object {
      return false;
    }
  }

  void Function() keep() {
    var held = true;
    _kept++;
    return () {
      if (held) _kept--;
      held = false;
    };
  }
}
