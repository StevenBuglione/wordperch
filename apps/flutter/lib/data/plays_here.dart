import 'package:flutter/foundation.dart';

import 'api/models.g.dart';

final unheardFormats = ValueNotifier<Set<String>>(const {});

bool playsHere(String? format) => !unheardFormats.value.contains(format);

bool partPlaysHere(AudiobookPart part) => playsHere(formatOf(part.mediaType));

int chaptersUnheard(AudiobookDetails copy) => copy.chapters
    .where((chapter) => !partPlaysHere(copy.parts[chapter.part]))
    .length;

String? formatOf(String mediaType) => switch (mediaType.replaceAll(' ', '')) {
  'audio/ogg;codecs=opus' => 'opus',
  'audio/ogg' => 'ogg',
  _ => null,
};
