import 'package:flutter/foundation.dart';

import 'offline/storage.dart';

class MenuChoice extends ValueNotifier<bool?> {
  MenuChoice() : super(null);
  static const _key = 'menu.beside';

  Future<void> load(QueueStore store) async {
    try {
      await store.access([_key], (bucket) {
        value ??= switch (bucket[_key]) {
          'open' => true,
          'folded' => false,
          _ => null,
        };
      });
    } on Object catch (_) {
      return;
    }
  }

  Future<void> choose(QueueStore store, {required bool open}) async {
    value = open;
    try {
      await store.access([_key], (bucket) {
        bucket[_key] = open ? 'open' : 'folded';
      });
    } on Object catch (_) {
      return;
    }
  }
}
