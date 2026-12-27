import 'dart:io';

import 'package:flutter/services.dart';

import 'sound_carrier.dart';

SoundCarrier? deviceCarrier() => Platform.isIOS ? ChannelCarrier() : null;

class ChannelCarrier implements SoundCarrier {
  ChannelCarrier() {
    channel.setMethodCallHandler((call) async {
      if (call.method != 'changed') return;
      for (final heard in [..._listeners]) {
        heard();
      }
    });
  }
  static const channel = MethodChannel('wordperch/sounds');
  static final _listeners = <void Function()>{};

  @override
  Future<void> order(String owner, String? cookie, List<SoundOrder> files) =>
      channel.invokeMethod<void>('order', {
        'owner': owner,
        'cookie': cookie,
        'files': [
          for (final file in files)
            {
              'recording': file.recording,
              'part': file.part,
              'address': '${file.address}',
              'bytes': file.bytes,
              'tag': file.tag,
              'metered': file.metered,
            },
        ],
      });

  @override
  Future<SoundsSeen> look(String owner) async {
    final seen = (await channel.invokeMapMethod<String, Object?>(
      'look',
      owner,
    ))!;
    return (
      answers: [
        for (final answer
            in (seen['answers']! as List).cast<Map<Object?, Object?>>())
          (
            recording: answer['recording'] as String,
            part: answer['part'] as int,
            status: answer['status'] as int,
            code: answer['code'] as String?,
            tag: answer['tag'] as String?,
            stored: answer['stored'] as bool,
          ),
      ],
      have: (seen['have']! as Map).cast<String, int>(),
      waits: {...(seen['waits']! as List).cast<String>()},
    );
  }

  @override
  Future<void> stop([String? recording]) =>
      channel.invokeMethod<void>('stop', recording);

  @override
  void Function() listen(void Function() changed) {
    void heard() => changed();
    _listeners.add(heard);
    return () => _listeners.remove(heard);
  }
}
