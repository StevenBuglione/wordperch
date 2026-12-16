typedef Rules = Map<String, dynamic>;

class ShelfDraft {
  ShelfDraft(this.smart, {Rules? original}) {
    name = original?['name'] as String? ?? '';
    description = original?['description'] as String? ?? '';
    sort = original?['sort'] as String? ?? (smart ? 'added' : 'manual');
    home = original?['home'] == true;
    shared = original?['shared'] == true;
    final rules = original?['rules'] as Rules? ?? {};
    for (final field in fields) {
      selected[field] = ((rules[field] as List?) ?? []).cast<String>().toSet();
    }
    days = rules['addedWithinDays'] as int?;
    min = hoursText(rules['minHours'] as num?);
    max = hoursText(rules['maxHours'] as num?);
  }

  static const fields = [
    'authors',
    'series',
    'genres',
    'libraries',
    'states',
    'formats',
    'ratings',
  ];
  static const choices = {
    'states': {
      'unread': 'Unread',
      'reading': 'Reading',
      'finished': 'Finished',
    },
    'formats': {'epub': 'EPUB', 'pdf': 'PDF', 'comic': 'Comics'},
    'ratings': {
      'loved': 'Loved it',
      'liked': 'Liked it',
      'not': 'Not for me',
      'unrated': 'Not rated',
    },
  };
  static const recent = {
    0: 'Any time',
    7: 'Last week',
    30: 'Last month',
    90: 'Last 3 months',
    365: 'Last year',
  };
  static String hoursText(num? value) => value == null
      ? ''
      : value == value.floor()
      ? value.toInt().toString()
      : ((value * 10).truncate() / 10).toString();
  static double? hours(String raw) {
    final v = double.tryParse(raw.trim().replaceAll(',', '.'));
    return v != null && v >= 0 && v <= 10000 ? v : null;
  }

  final bool smart;
  late String name, description, sort, min, max;
  late bool shared, home;
  int? days;
  final selected = <String, Set<String>>{};

  String? get ruleError {
    if (min.trim().isNotEmpty && hours(min) == null ||
        max.trim().isNotEmpty && hours(max) == null) {
      return 'Use a number from 0 to 10,000 hours.';
    }
    if ((hours(min) ?? 0) > (hours(max) ?? 10000)) {
      return 'The shortest time must come first.';
    }
    if (selected.values.any((v) => v.length > 50)) {
      return 'Choose up to 50 values for each rule.';
    }
    return null;
  }

  String? get problem {
    if (name.trim().isEmpty) return 'Give this shelf a name.';
    if (name.trim().length > 80) return 'Use up to 80 characters for the name.';
    if (description.length > 500) {
      return 'Use up to 500 characters for the description.';
    }
    return smart ? ruleError : null;
  }

  Rules get rules => {
    for (final field in fields)
      if (selected[field]!.isNotEmpty)
        field: field == 'libraries'
            ? (selected[field]!.toList()..sort())
            : choices.containsKey(field)
            ? choices[field]!.keys.where(selected[field]!.contains).toList()
            : selected[field]!.toList(),
    'addedWithinDays': ?days,
    'minHours': ?hours(min),
    'maxHours': ?hours(max),
  };
  String get summary => describe({});
  String describe(Map<String, String> libraries) {
    final writers = selected['authors']!.length;
    final series = selected['series']!.length;
    final parts = [
      selected['genres']!.join(' or '),
      if (writers > 0) '$writers ${writers == 1 ? 'author' : 'authors'}',
      if (series > 0) '$series series',
      for (final key in ['formats', 'states', 'ratings'])
        choices[key]!.entries
            .where((e) => selected[key]!.contains(e.key))
            .map((e) => e.value)
            .join(' or '),
      if (days != null) recent[days] ?? 'Last $days days',
      if (min.isNotEmpty && max.isNotEmpty)
        '$min to $max hours'
      else if (max.isNotEmpty)
        'Under $max hours'
      else if (min.isNotEmpty)
        'Over $min hours',
      libraries.entries
          .where((e) => selected['libraries']!.contains(e.key))
          .map((e) => e.value)
          .join(' or '),
    ].where((p) => p.isNotEmpty);
    return parts.isEmpty ? 'Every book' : parts.join(' · ');
  }

  Rules get input => {
    'kind': smart ? 'smart' : 'collection',
    'name': name.trim(),
    if (description.trim().isNotEmpty) 'description': description.trim(),
    if (smart) 'rules': rules,
    'sort': sort,
    'home': home,
    'shared': !smart && shared,
  };
}
