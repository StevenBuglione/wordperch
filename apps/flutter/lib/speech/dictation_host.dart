import 'dart:io';

import 'package:flutter/services.dart';

import 'dictation.dart';

Dictation create() => _AndroidPrompt();

class _AndroidPrompt implements Dictation {
  static const channel = MethodChannel('wordperch/dictation');
  int _generation = 0;
  @override
  Future<bool> available() async {
    if (!Platform.isAndroid) return false;
    try {
      return await channel.invokeMethod<bool>('available') ?? false;
    } on PlatformException {
      return false;
    } on MissingPluginException {
      return false;
    }
  }

  @override
  Future<String?> listen() async {
    if (!Platform.isAndroid) return null;
    final generation = ++_generation;
    try {
      final heard = await channel.invokeMethod<String>('listen');
      return _generation == generation ? heard : null;
    } on PlatformException {
      return null;
    } on MissingPluginException {
      return null;
    }
  }

  @override
  void stop() {}

  @override
  void cancel() {
    _generation++;
  }
}
