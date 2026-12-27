import 'package:flutter/foundation.dart';

import 'api/models.g.dart';

const doubtedFormats = {'ogg', 'opus'};

final unheardFormats = ValueNotifier<Set<String>>(const {});

Future<void> Function(String format)? whenFormatNeeded;

bool playsHere(String? format) {
  if (doubtedFormats.contains(format)) {
    whenFormatNeeded?.call(format!).ignore();
  }
  return !unheardFormats.value.contains(format);
}

bool partPlaysHere(AudiobookPart part) => playsHere(formatOf(part.mediaType));

int chaptersUnheard(AudiobookDetails copy) => copy.chapters
    .where((chapter) => !partPlaysHere(copy.parts[chapter.part]))
    .length;

String? onlyFormatOf(AudiobookDetails copy) =>
    switch ({for (final part in copy.parts) formatOf(part.mediaType)}) {
      final all when all.length == 1 => all.single,
      _ => null,
    };

Future<bool> anyPlaysHere(AudiobookDetails copy) async {
  for (final format in {
    for (final part in copy.parts) formatOf(part.mediaType),
  }) {
    if (doubtedFormats.contains(format)) await whenFormatNeeded?.call(format!);
  }
  return copy.parts.isEmpty || copy.parts.any(partPlaysHere);
}

String? formatOf(String mediaType) => switch (mediaType.replaceAll(' ', '')) {
  'audio/ogg;codecs=opus' => 'opus',
  'audio/ogg' => 'ogg',
  _ => null,
};
