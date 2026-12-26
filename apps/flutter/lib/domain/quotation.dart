final _opens = RegExp('^[“"«‘]');

String inQuotes(String words) => _opens.hasMatch(words) ? words : '“$words”';
