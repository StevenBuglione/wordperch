import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/painting.dart';

import '../data/cover_size.dart';

typedef CoverFetch = Future<SizedCover> Function(String id, CoverSize size);

class _Held {
  _Held(this.size);
  CoverSize size;
  bool sent = false, failed = false, none = false;
  int weight = 0;
  late final Future<MemoryImage?> picture;
}

class HeldCovers {
  HeldCovers(
    this._fetch, {
    required this.sizes,
    required this.most,
    this.heaviest,
  });
  final CoverFetch _fetch;
  final int most;
  final int? heaviest;
  bool sizes;
  final _held = <String, List<_Held>>{};
  final _shown = <String, ResizeImage>{};

  ResizeImage? last(String id) => _shown[id];

  bool none(String id) => _held[id]?.any((one) => one.none) ?? false;

  void remember(String id, ResizeImage image) {
    if (!_held.containsKey(id)) return;
    final prior = _shown[id];
    if (prior == null || (prior.width ?? 0) < (image.width ?? 0)) {
      _shown[id] = image;
    }
  }

  void replace(String id, MemoryImage? image) {
    _held[id] = [
      _Held(CoverSize.whole)
        ..sent = true
        ..none = image == null
        ..picture = Future.value(image),
    ];
    if (image == null) {
      _shown.remove(id);
    } else {
      _shown[id] = ResizeImage(
        image,
        width: 480,
        policy: ResizeImagePolicy.fit,
      );
    }
  }

  Future<MemoryImage?> cover(String id, int pixels) {
    final wanted = sizes ? CoverSize.atLeast(pixels) : CoverSize.whole;
    final found = _held.remove(id) ?? [];
    while (_full) {
      final oldest = _held.keys.first;
      _held.remove(oldest);
      _shown.remove(oldest);
    }
    _held[id] = found;
    final fitting = found.where((one) => one.size.index >= wanted.index);
    if (fitting.isNotEmpty) {
      return fitting
          .reduce((a, b) => b.size.index < a.size.index ? b : a)
          .picture;
    }
    if (found.where((one) => !one.sent).firstOrNull case final waiting?) {
      waiting.size = wanted;
      return waiting.picture;
    }
    final next = _Held(wanted);
    found.add(next);
    next.picture = _load(id, next, found);
    return next.picture;
  }

  bool get _full {
    if (_held.length >= most) return true;
    final limit = heaviest;
    return limit != null &&
        _held.values
                .expand((all) => all)
                .fold(0, (all, one) => all + one.weight) >
            limit;
  }

  Future<MemoryImage?> _load(String id, _Held held, List<_Held> all) async {
    if (sizes) await null;
    held.sent = true;
    final Uint8List? bytes;
    try {
      final reply = await _fetch(id, held.size);
      bytes = reply.bytes;
      held.size = reply.size;
    } on Object {
      held.failed = true;
      return _other(all);
    }
    if (bytes == null || bytes.isEmpty) {
      held.none = true;
      return null;
    }
    held.weight = bytes.length;
    return MemoryImage(bytes);
  }

  Future<MemoryImage?> _other(List<_Held> all) async {
    final others = all.where((one) => one.sent && !one.failed).toList();
    if (others.isEmpty) return null;
    return others.last.picture;
  }

  void clear() {
    _held.clear();
    _shown.clear();
  }
}
