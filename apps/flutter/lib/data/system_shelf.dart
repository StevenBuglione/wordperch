import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

typedef ShelvedBook = ({
  String id,
  String title,
  String? author,
  Uint8List? cover,
});

class SystemShelf {
  const SystemShelf();
  static const channel = MethodChannel('wordperch/shelf');
  static bool get supported =>
      !kIsWeb && defaultTargetPlatform == TargetPlatform.iOS;

  Future<void> _tell(String method, [Object? arguments]) async {
    if (!supported) return;
    try {
      await channel.invokeMethod<void>(method, arguments);
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
  }

  Future<void> show(List<ShelvedBook> books) => _tell('index', [
    for (final book in books)
      {
        'id': book.id,
        'title': book.title,
        'author': ?book.author,
        'cover': ?book.cover,
      },
  ]);

  Future<void> clear() => _tell('clear');

  Future<void> listen(
    ValueChanged<String> open, {
    Future<void> Function()? ready,
  }) async {
    if (!supported) return;
    Future<void> take() async {
      try {
        await ready?.call();
        final book = await channel.invokeMethod<String>('take');
        if (book != null) open(book);
      } on PlatformException catch (_) {
      } on MissingPluginException catch (_) {}
    }

    channel.setMethodCallHandler((call) async {
      if (call.method == 'open') await take();
    });
    await take();
  }

  void stop() {
    if (supported) channel.setMethodCallHandler(null);
  }
}
