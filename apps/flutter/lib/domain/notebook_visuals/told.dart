final _ended = RegExp(r'[.!?…。！？]$');

String told(Iterable<String> parts) => [
  for (final part in parts.map((part) => part.trim()))
    if (part.isNotEmpty) _ended.hasMatch(part) ? part : '$part.',
].join(' ');
