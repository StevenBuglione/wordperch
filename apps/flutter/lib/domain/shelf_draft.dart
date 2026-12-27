typedef Rules = Map<String, dynamic>;

enum ShelfProblem { hours, hoursOrder, tooMany, name, nameLong, description }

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
    'formats': ['epub', 'pdf', 'comic'],
    'states': ['unread', 'reading', 'finished'],
    'ratings': ['loved', 'liked', 'not', 'unrated'],
  };
  static const mostValues = 50;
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

  ShelfProblem? get ruleError {
    if (min.trim().isNotEmpty && hours(min) == null ||
        max.trim().isNotEmpty && hours(max) == null) {
      return ShelfProblem.hours;
    }
    if ((hours(min) ?? 0) > (hours(max) ?? 10000)) {
      return ShelfProblem.hoursOrder;
    }
    if (selected.values.any((v) => v.length > mostValues)) {
      return ShelfProblem.tooMany;
    }
    return null;
  }

  ShelfProblem? get problem {
    if (name.trim().isEmpty) return ShelfProblem.name;
    if (name.trim().length > 80) return ShelfProblem.nameLong;
    if (description.length > 500) {
      return ShelfProblem.description;
    }
    return smart ? ruleError : null;
  }

  Rules get rules => {
    for (final field in fields)
      if (selected[field]!.isNotEmpty)
        field: field == 'libraries'
            ? (selected[field]!.toList()..sort())
            : choices.containsKey(field)
            ? choices[field]!.where(selected[field]!.contains).toList()
            : selected[field]!.toList(),
    'addedWithinDays': ?days,
    'minHours': ?hours(min),
    'maxHours': ?hours(max),
  };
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
