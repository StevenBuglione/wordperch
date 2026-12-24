enum HyphenLanguage {
  english,
  spanish;

  static HyphenLanguage? of(String text) {
    final sample = text.length > 6000 ? text.substring(0, 6000) : text;
    final words = _word
        .allMatches(sample.toLowerCase())
        .map((m) => m[0]!)
        .toList();
    if (words.length < 12) return null;
    double share(Set<String> common) =>
        words.where(common.contains).length / words.length;
    final english = share(_englishWords), spanish = share(_spanishWords);
    if (english < .12 && spanish < .12) return null;
    return english >= spanish ? HyphenLanguage.english : HyphenLanguage.spanish;
  }

  static final _word = RegExp(r'\p{L}+', unicode: true);
  static const _englishWords = {
    'the',
    'and',
    'of',
    'to',
    'was',
    'he',
    'she',
    'it',
    'that',
    'had',
    'his',
    'her',
    'with',
    'for',
    'is',
    'you',
    'they',
    'were',
    'at',
    'on',
  };
  static const _spanishWords = {
    'el',
    'la',
    'de',
    'que',
    'y',
    'en',
    'los',
    'se',
    'las',
    'un',
    'por',
    'con',
    'una',
    'su',
    'para',
    'al',
    'lo',
    'del',
    'era',
    'había',
  };
}

class HyphenRules {
  const HyphenRules(this.language);
  final HyphenLanguage language;

  static const _least = 6, _before = 2, _after = 3;

  List<int> points(String word) {
    if (word.length < _least || _plain.stringMatch(word) != word) {
      return const [];
    }
    final lower = word.toLowerCase();
    if (lower.length != word.length ||
        word.substring(1) != lower.substring(1)) {
      return const [];
    }
    final found = language == HyphenLanguage.spanish
        ? _spanish(lower)
        : _english(lower);
    return [
      for (final at in found.toList()..sort())
        if (at >= _before && at <= word.length - _after) at,
    ];
  }

  static final _plain = RegExp(r'\p{L}+', unicode: true);
  static final _vowel = RegExp('[aeiouyáéíóúü]');
  static bool _sounds(String part) => _vowel.hasMatch(part);

  static const _together = {
    'bl',
    'br',
    'ch',
    'cl',
    'cr',
    'dr',
    'fl',
    'fr',
    'gl',
    'gr',
    'ph',
    'pl',
    'pr',
    'sh',
    'sk',
    'sl',
    'sm',
    'sn',
    'sp',
    'st',
    'sw',
    'th',
    'tr',
    'tw',
    'wh',
    'wr',
    'qu',
    'gh',
    'ck',
    'ng',
    'gn',
    'kn',
    'sc',
    'dg',
    'tc',
  };
  static const _heads = [
    'counter',
    'under',
    'inter',
    'super',
    'trans',
    'over',
    'after',
    'every',
    'some',
    'them',
    'out',
    'dis',
    'mis',
    'non',
    'sub',
    'un',
  ];
  static const _tails = [
    'selves',
    'self',
    'ments',
    'ment',
    'nesses',
    'ness',
    'fully',
    'ful',
    'lessly',
    'less',
    'ships',
    'ship',
    'hood',
    'tions',
    'tion',
    'sions',
    'sion',
    'where',
    'thing',
    'things',
    'ward',
    'wards',
    'body',
    'ly',
  ];
  static const _endings = {
    'er',
    'ers',
    'ed',
    'est',
    'en',
    'ens',
    'ing',
    'ings',
    'y',
    'ish',
    'able',
    'age',
    'or',
    'ors',
    'es',
    'al',
    'ic',
    'ist',
    'ists',
    'ingly',
  };

  static Set<int> _english(String word) {
    final found = <int>{};
    for (final head in _heads) {
      if (word.startsWith(head) &&
          word.length - head.length >= 4 &&
          _sounds(word.substring(head.length))) {
        if (head == 'un' && _sounds(word[2])) continue;
        found.add(head.length);
        break;
      }
    }
    var end = word.length;
    for (final tail in _tails) {
      final at = word.length - tail.length;
      if (word.endsWith(tail) && at >= 3 && _sounds(word.substring(0, at))) {
        found.add(at);
        end = at;
        break;
      }
    }
    for (var i = 1; i + 2 < end; i++) {
      final left = word[i], right = word[i + 1];
      if (_sounds(left) || _sounds(right) || !_sounds(word[i - 1])) continue;
      if (left == 'w' || left == 'h' || right == 'h') continue;
      final rest = word.substring(i + 1, end);
      if (!_sounds(rest) || !_opens(rest)) continue;
      if (left == right) {
        if (left == 'l' && _endings.contains(rest.substring(1))) continue;
        if (left == 's' && _endings.contains(rest.substring(1))) continue;
        found.add(i + 1);
        continue;
      }
      if (_together.contains('$left$right')) continue;
      if (_endings.contains(rest.substring(1))) continue;
      found.add(i + 1);
    }
    return found;
  }

  static bool _opens(String rest) =>
      _sounds(rest[1]) ||
      rest.length > 2 &&
          _together.contains(rest.substring(0, 2)) &&
          !const {
            'ck',
            'ng',
            'gh',
            'dg',
            'gn',
          }.contains(rest.substring(0, 2)) &&
          _sounds(rest[2]);

  static const _joined = {
    'bl',
    'br',
    'ch',
    'cl',
    'cr',
    'dr',
    'fl',
    'fr',
    'gl',
    'gr',
    'll',
    'pl',
    'pr',
    'rr',
    'tr',
  };
  static bool _strong(String letter) => 'aeoáéíóú'.contains(letter);

  static Set<int> _spanish(String word) {
    final found = <int>{};
    var last = -1;
    for (var i = 0; i < word.length; i++) {
      final silent =
          word[i] == 'u' &&
          i > 0 &&
          (word[i - 1] == 'q' || word[i - 1] == 'g') &&
          i + 1 < word.length &&
          'eéií'.contains(word[i + 1]);
      if (!_sounds(word[i]) || word[i] == 'y' || silent) continue;
      if (last >= 0 && last < i - 1) {
        final between = i - last - 1 - (word[i - 1] == 'u' ? 1 : 0);
        if (between >= 1 && !_sounds(word[last + 1])) {
          final cluster = word.substring(last + 1, last + 1 + between);
          final keeps =
              cluster.length > 1 &&
              _joined.contains(cluster.substring(cluster.length - 2));
          found.add(last + 1 + cluster.length - (keeps ? 2 : 1));
        }
      } else if (last == i - 1 &&
          last >= 0 &&
          _strong(word[last]) &&
          _strong(word[i])) {
        last = i;
        continue;
      }
      last = i;
    }
    return found;
  }
}
