import 'dart:async';

import 'package:flutter/foundation.dart';

import 'storage.dart';

class WatchedStore implements QueueStore {
  WatchedStore(this.inner, {ValueNotifier<bool>? refused})
    : refused = refused ?? onThisDevice;
  static final onThisDevice = ValueNotifier(false);
  static final _gone = <String>{};
  static void forgetForGood(String owner) => _gone.add(owner);
  static bool _forgotten(String key) =>
      _gone.any((owner) => key.endsWith('.$owner') || key.contains('.$owner.'));

  final QueueStore inner;
  final ValueNotifier<bool> refused;

  @override
  Future<void> access(List<String> keys, Mutation change) async {
    if (keys.any(_forgotten)) {
      change({for (final key in keys) key: null});
      return;
    }
    var ownFault = false;
    try {
      await inner.access(keys, (bucket) {
        try {
          change(bucket);
        } on Object {
          ownFault = true;
          rethrow;
        }
      });
      refused.value = false;
    } on Object {
      if (!ownFault) refused.value = true;
      rethrow;
    }
  }

  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) =>
      inner.sendInTurn(kind, work);

  @override
  void Function() listen(void Function(String key) changed) =>
      inner.listen(changed);
}

void Function() whenRefused(ValueNotifier<bool> refused, VoidCallback say) {
  var over = false;
  void look() {
    if (refused.value && !over) say();
  }

  refused.addListener(look);
  if (refused.value) unawaited(Future(look));
  return () {
    over = true;
    refused.removeListener(look);
  };
}
