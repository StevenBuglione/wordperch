bool _names(List<String> ids) =>
    ids.every((s) => s.trim().isNotEmpty && s.length <= 200);
bool _unique(List<String> ids) =>
    ids.length == ids.toSet().length && _names(ids);
bool validLabel(String name) =>
    name.trim().isNotEmpty &&
    name.trim().length <= 80 &&
    !RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(name);
bool validShelfOrder(List<String> ids) =>
    ids.isNotEmpty && ids.length <= 5000 && _unique(ids);
bool validBookChange(List<String> add, List<String> remove) {
  final ids = [...add, ...remove];
  return ids.isNotEmpty && ids.length <= 500 && _names(ids);
}

class ShelfRules {
  const ShelfRules({
    this.authors = const [],
    this.series = const [],
    this.genres = const [],
    this.formats = const [],
    this.states = const [],
    this.ratings = const [],
    this.libraries = const [],
    this.addedWithinDays,
    this.minHours,
    this.maxHours,
  });
  final List<String> authors,
      series,
      genres,
      formats,
      states,
      ratings,
      libraries;
  final int? addedWithinDays;
  final double? minHours, maxHours;
  static const allowedFormats = {'epub', 'pdf', 'comic'};
  static const allowedStates = {'unread', 'reading', 'finished'};
  static const allowedRatings = {'loved', 'liked', 'not', 'unrated'};
  bool get valid {
    final days = addedWithinDays, min = minHours, max = maxHours;
    return [
          authors,
          series,
          genres,
          formats,
          states,
          ratings,
          libraries,
        ].every((v) => v.length <= 50 && _unique(v)) &&
        formats.every(allowedFormats.contains) &&
        states.every(allowedStates.contains) &&
        ratings.every(allowedRatings.contains) &&
        (days == null || days >= 1 && days <= 36500) &&
        (min == null || min >= 0 && min <= 10000) &&
        (max == null || max >= 0 && max <= 10000) &&
        (min == null || max == null || min <= max);
  }

  Map<String, Object> toJson() => {
    'authors': authors,
    'series': series,
    'genres': genres,
    'formats': formats,
    'states': states,
    'ratings': ratings,
    'libraries': libraries,
    'addedWithinDays': ?addedWithinDays,
    'minHours': ?minHours,
    'maxHours': ?maxHours,
  };
}

bool validShelf({
  required String name,
  required String kind,
  String? description,
  String? sort,
  bool shared = false,
  ShelfRules? rules,
}) {
  final smart = kind == 'smart';
  return (smart || kind == 'collection') &&
      validLabel(name) &&
      (description?.length ?? 0) <= 500 &&
      (sort == null ||
          {'added', 'title', 'author', if (!smart) 'manual'}.contains(sort)) &&
      smart == (rules != null) &&
      (rules == null || rules.valid) &&
      !(shared && smart);
}
