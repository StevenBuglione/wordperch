import 'package:flutter/foundation.dart';

final unheardFormats = ValueNotifier<Set<String>>(const {});

bool playsHere(String? format) => !unheardFormats.value.contains(format);

String? formatOf(String mediaType) => switch (mediaType.replaceAll(' ', '')) {
  'audio/ogg;codecs=opus' => 'opus',
  'audio/ogg' => 'ogg',
  _ => null,
};
