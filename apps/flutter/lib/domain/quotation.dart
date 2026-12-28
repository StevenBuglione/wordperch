final _opens = RegExp('^[“"«‘]');

bool opensWithQuote(String words) => _opens.hasMatch(words);

String quotedIn(String language, String words) =>
    language == 'es' ? '«$words»' : '“$words”';
